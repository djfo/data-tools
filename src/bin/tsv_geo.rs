use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use data::{
    geo_batch_result_line, geo_results_to_tsv, geo_status_line, parse_geo_results,
    ColumnMapping, ColumnRef, Error, GeoQuery, GeoResult, StructuredQuery, Table,
    GEO_BATCH_HEADER,
};

const DEFAULT_BASE_URL: &str = "https://nominatim.openstreetmap.org/search";
const USER_AGENT: &str = concat!("tsv-geo/", env!("CARGO_PKG_VERSION"));
/// Delay between requests in batch mode: the public Nominatim instance is
/// rate-limited to 1 request per second.
const BATCH_DELAY: std::time::Duration = std::time::Duration::from_millis(1100);

const USAGE: &str = "Usage: tsv-geo [OPTIONS] [QUERY]
       tsv-geo --input <file.tsv> (--q-col COL | --street-col COL | ...) [OPTIONS]

Geocode a place with Nominatim (OpenStreetMap's public geocoding API) and
print the results as TSV on stdout (header row included).

Single query — either a free-form query as a positional argument (sent as
q=):

  tsv-geo \"Stephansdom, Wien\"

or a structured query via options (only the given fields are sent):

  tsv-geo --street \"Stephansplatz 1\" --city Wien --countrycode at

Batch mode — geocode a list of addresses from a TSV file, one row per
query; each column selector is a zero-based column index or a header name:

  tsv-geo --input addresses.tsv --street-col street --city-col City --countrycode-col 6

Arguments:
  QUERY                 free-form query (q=); cannot be combined with the
                        structured options or --input

Options:
  --input <PATH>        TSV file with one address per row (first row is
                        the header); requires at least one column selector
  --q-col <COL>         column with a free-form query (q=) per row
  --street-col <COL>    column with the street per row
  --city-col <COL>      column with the city per row
  --county-col <COL>    column with the county per row
  --state-col <COL>     column with the state per row
  --country-col <COL>   column with the country per row
  --postalcode-col <COL>  column with the postal code per row
  --countrycode-col <COL> column with the ISO country code per row
  --street <S>          street name and house number (single query)
  --city <S>            city, town or village (single query)
  --county <S>          county (single query)
  --state <S>           state or province (single query)
  --country <S>         country name or ISO code (single query)
  --postalcode <S>      postal code (single query)
  --countrycode <S>     ISO 3166-1alpha2 country code, e.g. at, de (single query)
  -e, --escape          in batch mode, decode escaped input fields (as
                        produced by `xlsx -e`)
  -l, --limit <N>       maximum number of results per query (default: 10)
      --base-url <URL>  search endpoint
                        (default: https://nominatim.openstreetmap.org/search)
  -h, --help            show this help

All --option forms also accept --option=value. In batch mode, each output
row carries the zero-based input row index plus a status column (ok, error
or skipped) with an error message, and requests are spaced 1.1s apart to
respect the rate limit of the public Nominatim instance.
";

struct Options {
    input: Option<String>,
    mapping: ColumnMapping,
    escape: bool,
    query: Option<GeoQuery>,
    limit: Option<usize>,
    base_url: String,
}

fn main() -> ExitCode {
    let options = match parse_args() {
        Ok(options) => options,
        Err(code) => return code,
    };
    match run(&options) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("tsv-geo: {e}");
            ExitCode::FAILURE
        }
    }
}

fn parse_args() -> Result<Options, ExitCode> {
    let mut free_form: Option<String> = None;
    let mut structured = StructuredQuery::default();
    let mut input: Option<String> = None;
    let mut mapping = ColumnMapping::default();
    let mut escape = false;
    let mut limit: Option<usize> = None;
    let mut base_url: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f.to_string(), Some(v.to_string())),
            _ => (arg, None),
        };
        let mut value = |name: &str| -> Result<String, ExitCode> {
            match &inline {
                Some(v) => Ok(v.clone()),
                None => match args.next() {
                    Some(v) => Ok(v),
                    None => {
                        eprintln!("missing value for {name}\n{USAGE}");
                        Err(ExitCode::from(2))
                    }
                },
            }
        };
        let mut column = |name: &str, target: &mut Option<ColumnRef>| -> Result<(), ExitCode> {
            *target = Some(ColumnRef::parse(&value(name)?));
            Ok(())
        };
        match flag.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Err(ExitCode::SUCCESS);
            }
            "-e" | "--escape" => escape = true,
            "--input" => input = Some(value("--input")?),
            "--q-col" => column("--q-col", &mut mapping.q)?,
            "--street-col" => column("--street-col", &mut mapping.street)?,
            "--city-col" => column("--city-col", &mut mapping.city)?,
            "--county-col" => column("--county-col", &mut mapping.county)?,
            "--state-col" => column("--state-col", &mut mapping.state)?,
            "--country-col" => column("--country-col", &mut mapping.country)?,
            "--postalcode-col" => column("--postalcode-col", &mut mapping.postalcode)?,
            "--countrycode-col" => column("--countrycode-col", &mut mapping.countrycode)?,
            "--street" => structured.street = Some(value("--street")?),
            "--city" => structured.city = Some(value("--city")?),
            "--county" => structured.county = Some(value("--county")?),
            "--state" => structured.state = Some(value("--state")?),
            "--country" => structured.country = Some(value("--country")?),
            "--postalcode" => structured.postalcode = Some(value("--postalcode")?),
            "--countrycode" => structured.countrycode = Some(value("--countrycode")?),
            "-l" | "--limit" => {
                let v = value("--limit")?;
                match v.parse::<usize>() {
                    Ok(n) if limit.is_none() => limit = Some(n),
                    Ok(_) => {
                        eprintln!("unexpected extra argument: {v}\n{USAGE}");
                        return Err(ExitCode::from(2));
                    }
                    Err(_) => {
                        eprintln!("invalid limit: {v:?}\n{USAGE}");
                        return Err(ExitCode::from(2));
                    }
                }
            }
            "--base-url" => base_url = Some(value("--base-url")?),
            s if s.starts_with("-l") && s.len() > 2 => match s[2..].parse::<usize>() {
                Ok(n) if limit.is_none() => limit = Some(n),
                _ => {
                    eprintln!("invalid limit: {s:?}\n{USAGE}");
                    return Err(ExitCode::from(2));
                }
            },
            s if s.starts_with('-') => {
                eprintln!("unknown option: {s}\n{USAGE}");
                return Err(ExitCode::from(2));
            }
            s => {
                if free_form.is_some() {
                    eprintln!("unexpected extra argument: {s}\n{USAGE}");
                    return Err(ExitCode::from(2));
                }
                free_form = Some(s.to_string());
            }
        }
    }

    let query = if input.is_some() {
        if free_form.is_some() || !structured.is_empty() {
            eprintln!("cannot combine --input with a query or structured options\n{USAGE}");
            return Err(ExitCode::from(2));
        }
        if mapping.is_empty() {
            eprintln!("--input requires at least one column selector (--q-col, --street-col, ...)\n{USAGE}");
            return Err(ExitCode::from(2));
        }
        None
    } else {
        if !mapping.is_empty() {
            eprintln!("column selectors (--q-col, --street-col, ...) require --input\n{USAGE}");
            return Err(ExitCode::from(2));
        }
        if let Some(q) = free_form {
            if !structured.is_empty() {
                eprintln!("cannot combine a free-form query with structured options\n{USAGE}");
                return Err(ExitCode::from(2));
            }
            Some(GeoQuery::FreeForm(q))
        } else if !structured.is_empty() {
            Some(GeoQuery::Structured(structured))
        } else {
            eprint!("{USAGE}");
            return Err(ExitCode::from(2));
        }
    };

    Ok(Options {
        input,
        mapping,
        escape,
        query,
        limit,
        base_url: base_url.unwrap_or_else(|| DEFAULT_BASE_URL.to_string()),
    })
}

fn run(options: &Options) -> Result<bool, Error> {
    match &options.input {
        Some(input) => run_batch(options, input),
        None => {
            let query = options
                .query
                .as_ref()
                .expect("single mode always has a query");
            let results = search(&options.base_url, query, options.limit)?;
            let mut out = std::io::stdout().lock();
            out.write_all(geo_results_to_tsv(&results).as_bytes())?;
            Ok(true)
        }
    }
}

/// Query Nominatim's `/search` endpoint and parse the results.
fn search(base_url: &str, query: &GeoQuery, limit: Option<usize>) -> Result<Vec<GeoResult>, Error> {
    let mut request = ureq::get(base_url)
        .query("format", "jsonv2")
        .header("Accept", "application/json")
        .header("User-Agent", USER_AGENT);
    if let Some(n) = limit {
        request = request.query("limit", n.to_string());
    }
    for (key, value) in query.params() {
        request = request.query(key, value);
    }
    let mut response = request.call().map_err(|e| Error::Http(e.to_string()))?;
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| Error::Http(e.to_string()))?;
    parse_geo_results(&body)
}

/// Batch mode: geocode each row of the input TSV file. Returns Ok(false)
/// when at least one row failed (a warning is printed per failed row).
fn run_batch(options: &Options, input: &str) -> Result<bool, Error> {
    let table = Table::read(Path::new(input), options.escape)?;
    let duplicates = table.duplicate_headers();
    if !duplicates.is_empty() {
        eprintln!(
            "tsv-geo: warning: duplicate column name(s): {} (using the first occurrence)",
            duplicates.join(", ")
        );
    }
    let mut out = std::io::stdout().lock();
    out.write_all(format!("{GEO_BATCH_HEADER}\n").as_bytes())?;
    let mut failed = false;
    let mut requests = 0usize;
    for (i, _row) in table.rows() {
        let query = match options.mapping.query(&table, i) {
            Ok(q) => q,
            Err(e) => {
                eprintln!("tsv-geo: warning: row {i}: {e}");
                out.write_all(geo_status_line(i, "error", &e.to_string()).as_bytes())?;
                failed = true;
                continue;
            }
        };
        if matches!(&query, GeoQuery::Structured(s) if s.is_empty()) {
            eprintln!("tsv-geo: warning: row {i}: no query fields set, skipped");
            out.write_all(geo_status_line(i, "skipped", "no query fields set").as_bytes())?;
            continue;
        }
        if requests > 0 {
            std::thread::sleep(BATCH_DELAY);
        }
        requests += 1;
        match search(&options.base_url, &query, options.limit) {
            Ok(results) => {
                for r in &results {
                    out.write_all(geo_batch_result_line(r, i).as_bytes())?;
                }
            }
            Err(e) => {
                eprintln!("tsv-geo: warning: row {i}: {e}");
                out.write_all(geo_status_line(i, "error", &e.to_string()).as_bytes())?;
                failed = true;
            }
        }
    }
    Ok(!failed)
}

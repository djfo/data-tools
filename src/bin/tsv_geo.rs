use std::io::Write;
use std::process::ExitCode;

use data::{geo_results_to_tsv, parse_geo_results, Error, GeoQuery, StructuredQuery};

const DEFAULT_BASE_URL: &str = "https://nominatim.openstreetmap.org/search";
const USER_AGENT: &str = concat!("tsv-geo/", env!("CARGO_PKG_VERSION"));

const USAGE: &str = "Usage: tsv-geo [OPTIONS] [QUERY]

Geocode a place with Nominatim (OpenStreetMap's public geocoding API) and
print the results as TSV on stdout (header row included).

Either give a free-form query as a positional argument (sent as q=):

  tsv-geo \"Stephansdom, Wien\"

or a structured query via options (only the given fields are sent):

  tsv-geo --street \"Stephansplatz 1\" --city Wien --countrycode at

Arguments:
  QUERY                 free-form query (q=); cannot be combined with the
                        structured options below

Options:
  --street <S>          street name and house number
  --city <S>            city, town or village
  --county <S>          county
  --state <S>           state or province
  --country <S>         country name or ISO code
  --postalcode <S>      postal code
  --countrycode <S>     ISO 3166-1alpha2 country code (e.g. at, de)
  -l, --limit <N>       maximum number of results (default: 10)
      --base-url <URL>  search endpoint
                        (default: https://nominatim.openstreetmap.org/search)
  -h, --help            show this help

All --option forms also accept --option=value. The public Nominatim instance
is rate-limited to 1 request per second.
";

struct Options {
    query: GeoQuery,
    limit: Option<usize>,
    base_url: String,
}

fn main() -> ExitCode {
    let options = match parse_args() {
        Ok(options) => options,
        Err(code) => return code,
    };
    match run(&options.base_url, &options.query, options.limit) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tsv-geo: {e}");
            ExitCode::FAILURE
        }
    }
}

fn parse_args() -> Result<Options, ExitCode> {
    let mut free_form: Option<String> = None;
    let mut structured = StructuredQuery::default();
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
        match flag.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Err(ExitCode::SUCCESS);
            }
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

    let query = if let Some(q) = free_form {
        if !structured.is_empty() {
            eprintln!("cannot combine a free-form query with structured options\n{USAGE}");
            return Err(ExitCode::from(2));
        }
        GeoQuery::FreeForm(q)
    } else if !structured.is_empty() {
        GeoQuery::Structured(structured)
    } else {
        eprint!("{USAGE}");
        return Err(ExitCode::from(2));
    };

    Ok(Options {
        query,
        limit,
        base_url: base_url.unwrap_or_else(|| DEFAULT_BASE_URL.to_string()),
    })
}

fn run(base_url: &str, query: &GeoQuery, limit: Option<usize>) -> Result<(), Error> {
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
    let results = parse_geo_results(&body)?;
    let mut out = std::io::stdout().lock();
    out.write_all(geo_results_to_tsv(&results).as_bytes())?;
    Ok(())
}

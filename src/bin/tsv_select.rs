use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use data::{to_tsv_line, ColumnRef, Error, NonEmpty, Table};

const USAGE: &str = "Usage: tsv-select <file.tsv> [-f COL,COL,...] [-e]

Read a TSV file and print it to stdout, line by line. The first row is
the header row.

Options:
  -f, --fields <LIST>  comma-separated columns to keep, in the given
                       order; each entry is a zero-based column index
                       (e.g. -f 2,0) or a header name (e.g. -f City,Name)
  -e, --escape         decode escaped input fields (as produced by
                       `xlsx -e`) and escape output fields, so each
                       record stays on one line; without -e the TSV
                       passes through raw
  -h, --help           show this help
";

struct Options {
    file: String,
    fields: Option<NonEmpty<ColumnRef>>,
    escape: bool,
}

fn main() -> ExitCode {
    let options = match parse_args() {
        Ok(options) => options,
        Err(code) => return code,
    };
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tsv-select: {e}");
            ExitCode::FAILURE
        }
    }
}

fn parse_args() -> Result<Options, ExitCode> {
    let mut file: Option<String> = None;
    let mut fields: Option<String> = None;
    let mut escape = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Err(ExitCode::SUCCESS);
            }
            "-e" | "--escape" => escape = true,
            "-f" | "--fields" => match args.next() {
                Some(value) => fields = Some(value),
                None => {
                    eprintln!("missing value for -f\n{USAGE}");
                    return Err(ExitCode::from(2));
                }
            },
            s if s.starts_with("-f") && s.len() > 2 => fields = Some(s[2..].to_string()),
            s if s.starts_with('-') => {
                eprintln!("unknown option: {s}\n{USAGE}");
                return Err(ExitCode::from(2));
            }
            s => {
                if file.is_some() {
                    eprintln!("unexpected extra argument: {s}\n{USAGE}");
                    return Err(ExitCode::from(2));
                }
                file = Some(s.to_string());
            }
        }
    }
    let Some(file) = file else {
        eprint!("{USAGE}");
        return Err(ExitCode::from(2));
    };
    let fields = match fields {
        Some(spec) => {
            let refs: Vec<ColumnRef> = spec
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ColumnRef::parse)
                .collect();
            Some(NonEmpty::new(refs).map_err(|_| {
                eprintln!("empty column list: {spec:?}\n{USAGE}");
                ExitCode::from(2)
            })?)
        }
        None => None,
    };
    Ok(Options {
        file,
        fields,
        escape,
    })
}

fn run(options: &Options) -> Result<(), Error> {
    let table = Table::read(Path::new(&options.file), options.escape)?;
    let columns: Option<Vec<usize>> = match &options.fields {
        Some(refs) => {
            if refs.iter().any(|r| matches!(r, ColumnRef::Name(_))) {
                let duplicates = table.duplicate_headers();
                if !duplicates.is_empty() {
                    eprintln!(
                        "tsv-select: warning: duplicate column name(s): {} \
                         (using the first occurrence)",
                        duplicates.join(", ")
                    );
                }
            }
            Some(
                refs.iter()
                    .map(|r| table.resolve(r))
                    .collect::<Result<Vec<_>, _>>()?,
            )
        }
        None => None,
    };
    let mut out = std::io::stdout().lock();
    let mut write_row = |row: &[String]| -> Result<(), Error> {
        out.write_all(to_tsv_line(row, columns.as_deref(), options.escape).as_bytes())?;
        Ok(())
    };
    write_row(&table.header.to_vec())?;
    for row in &table.rows {
        write_row(row)?;
    }
    Ok(())
}

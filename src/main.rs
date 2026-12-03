use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use data::{
    column_header, parse_columns, parse_header_format, read_first_sheet, to_tsv, Error, HeaderFormat,
};

const USAGE: &str = "Usage: xlsx <file.xlsx> [-f A,C,E] [-e] [-x | --header-format <none|excel>]

Convert the first worksheet of an Excel document to TSV on stdout.

Options:
  -f, --fields <LIST>  comma-separated Excel columns to keep, in the given
                       order; entries may be single columns or inclusive
                       ranges using Excel's colon operator
                       (e.g. -f A,C,E or -f A:D,P,Q,AA:AZ)
  -e, --escape         backslash-escape backslash, tab, CR and LF in fields
                       (as \\\\, \\t, \\r, \\n) so each record stays on one line
  -x                   shorthand for --header-format excel
      --header-format <FORMAT>
                       header row to prepend: none (default) or excel
                       (Excel column names A, B, ..., AA, ...; with -f the
                       names of the selected columns)
  -h, --help           show this help
";

fn main() -> ExitCode {
    let mut file: Option<String> = None;
    let mut fields: Option<String> = None;
    let mut escape = false;
    let mut header = HeaderFormat::None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "-e" | "--escape" => escape = true,
            "-x" => header = HeaderFormat::Excel,
            "--header-format" => match args.next() {
                Some(value) => match parse_header_format(&value) {
                    Ok(h) => header = h,
                    Err(e) => {
                        eprintln!("xlsx: {e}\n{USAGE}");
                        return ExitCode::from(2);
                    }
                },
                None => {
                    eprint!("{USAGE}");
                    return ExitCode::from(2);
                }
            },
            s if s.starts_with("--header-format=") => {
                match parse_header_format(&s["--header-format=".len()..]) {
                    Ok(h) => header = h,
                    Err(e) => {
                        eprintln!("xlsx: {e}\n{USAGE}");
                        return ExitCode::from(2);
                    }
                }
            }
            "-f" | "--fields" => match args.next() {
                Some(value) => fields = Some(value),
                None => {
                    eprint!("{USAGE}");
                    return ExitCode::from(2);
                }
            },
            s if s.starts_with("-f") && s.len() > 2 => fields = Some(s[2..].to_string()),
            s if s.starts_with('-') => {
                eprintln!("unknown option: {s}\n{USAGE}");
                return ExitCode::from(2);
            }
            s => {
                if file.is_some() {
                    eprintln!("unexpected extra argument: {s}\n{USAGE}");
                    return ExitCode::from(2);
                }
                file = Some(s.to_string());
            }
        }
    }
    let Some(file) = file else {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    };

    match run(&file, fields.as_deref(), escape, header) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xlsx: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(file: &str, fields: Option<&str>, escape: bool, header: HeaderFormat) -> Result<(), Error> {
    let columns = match fields {
        Some(spec) => Some(parse_columns(spec)?),
        None => None,
    };
    let rows = read_first_sheet(Path::new(file))?;
    let mut out = std::io::stdout().lock();
    if header == HeaderFormat::Excel {
        let names = [column_header(&rows, columns.as_deref())];
        out.write_all(to_tsv(&names, None, escape).as_bytes())?;
    }
    out.write_all(to_tsv(&rows, columns.as_deref(), escape).as_bytes())?;
    Ok(())
}

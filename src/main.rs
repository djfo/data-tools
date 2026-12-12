use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use clap::Parser;

use data::{
    column_header, drop_rows, parse_columns, parse_header_format, parse_row_count,
    read_first_sheet, to_tsv, Error, HeaderFormat,
};

/// Convert the first worksheet of an Excel document to TSV on stdout.
#[derive(Parser)]
#[command(name = "xlsx")]
struct Cli {
    /// Excel file to convert
    file: String,

    /// Comma-separated Excel columns to keep, in the given order; entries may
    /// be single columns or inclusive ranges using Excel's colon operator
    /// (e.g. -f A,C,E or -f A:D,P,Q,AA:AZ)
    #[arg(short, long, value_name = "LIST", overrides_with = "fields")]
    fields: Option<String>,

    /// Drop the first N rows of the input (e.g. to remove header rows)
    #[arg(
        short,
        long,
        value_name = "N",
        value_parser = parse_row_count,
        default_value_t = 0,
        overrides_with = "drop"
    )]
    drop: usize,

    /// Backslash-escape backslash, tab, CR and LF in fields so each record
    /// stays on one line
    #[arg(short, long)]
    escape: bool,

    /// Header row to prepend: none (default) or excel (Excel column names
    /// A, B, ..., AA, ...; with -f the names of the selected columns)
    #[arg(
        long,
        value_name = "FORMAT",
        value_parser = parse_header_format,
        overrides_with = "header_format"
    )]
    header_format: Option<HeaderFormat>,
}

fn main() -> ExitCode {
    let iter = std::env::args();
    let mapped = iter.flat_map(|arg| {
        if &arg == "-x" {
            vec!["--header-format".to_string(), "excel".to_string()]
        } else if arg.starts_with("-")
            && arg.len() > 1
            && arg[1..].bytes().all(|b| b.is_ascii_digit())
        {
            match arg[1..].parse::<usize>() {
                Ok(n) => vec!["-d".to_string(), n.to_string()],
                Err(_) => std::process::exit(2),
            }
        } else {
            vec![arg.clone()]
        }
    });
    let cli = Cli::parse_from(mapped);
    let header = cli.header_format.unwrap_or_default();
    match run(
        &cli.file,
        cli.fields.as_deref(),
        cli.drop,
        cli.escape,
        header,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xlsx: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(
    file: &str,
    fields: Option<&str>,
    drop: usize,
    escape: bool,
    header: HeaderFormat,
) -> Result<(), Error> {
    let columns = match fields {
        Some(spec) => Some(parse_columns(spec)?.to_vec()),
        None => None,
    };
    let rows = read_first_sheet(Path::new(file))?;
    let mut out = std::io::stdout().lock();
    if header == HeaderFormat::Excel {
        let names = [column_header(&rows, columns.as_deref())];
        out.write_all(to_tsv(&names, None, escape).as_bytes())?;
    }
    let rows = drop_rows(rows, drop);
    out.write_all(to_tsv(&rows, columns.as_deref(), escape).as_bytes())?;
    Ok(())
}

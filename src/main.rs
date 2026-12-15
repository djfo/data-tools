use core::args::Args;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use clap::Parser;

use data::{
    Error, HeaderFormat, column_header, drop_rows, parse_columns, parse_header_format,
    parse_row_count, read_first_sheet, to_tsv,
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
    let cli: Cli = Args::new()
        .alias("-x", vec!["--header-format", "excel"])
        .numeric_shorthand("-d")
        .parse();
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

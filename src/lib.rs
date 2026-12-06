//! Core logic for the `data` command-line tools.
//!
//! The domain libraries live in workspace crates and are re-exported here
//! so the binaries can keep using `data::…` paths: [`excel_lib`],
//! [`tsv_lib`], [`geo_lib`], [`md_lib`] and [`core`].

pub use core::{Error, NonEmpty};
pub use excel_lib::{column_index, column_name, parse_columns, read_first_sheet};
pub use geo_lib::{
    geo_augmented_line, geo_result_line, geo_results_to_tsv, parse_geo_results, ColumnMapping,
    GeoColumn, GeoQuery, GeoResult, StructuredQuery, GEO_DEFAULT_COLUMNS, GEO_HEADER,
};
pub use md_lib::{md_escape, parse_alignment, to_markdown, Alignment};
pub use tsv_lib::{escape_cell, to_tsv, to_tsv_line, unescape_cell, ColumnRef, Table};

/// Header row style for TSV output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeaderFormat {
    /// No added header row.
    #[default]
    None,
    /// Prepend a row of Excel column names (A, B, ..., AA, ...).
    Excel,
}

/// Parse a header format name: `none` or `excel`.
pub fn parse_header_format(spec: &str) -> Result<HeaderFormat, Error> {
    match spec {
        "none" => Ok(HeaderFormat::None),
        "excel" => Ok(HeaderFormat::Excel),
        _ => Err(Error::InvalidHeaderFormat(format!(
            "{spec:?} (expected none or excel)"
        ))),
    }
}

/// Build the Excel column name header row. With `columns` (zero-based) the
/// names of the selected columns in the given order; otherwise `A..` up to the
/// widest row.
pub fn column_header(rows: &[Vec<String>], columns: Option<&[usize]>) -> Vec<String> {
    match columns {
        Some(cols) => cols.iter().map(|&i| column_name(i)).collect(),
        None => (0..rows.iter().map(Vec::len).max().unwrap_or(0))
            .map(column_name)
            .collect(),
    }
}

/// Parse a non-negative row count made of ASCII digits only.
pub fn parse_row_count(spec: &str) -> Result<usize, Error> {
    if spec.is_empty() || !spec.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::InvalidRowCount(format!("{spec:?}")));
    }
    spec.parse()
        .map_err(|_| Error::InvalidRowCount(format!("{spec:?}")))
}

/// Drop the first `n` rows.
pub fn drop_rows(rows: Vec<Vec<String>>, n: usize) -> Vec<Vec<String>> {
    rows.into_iter().skip(n).collect()
}

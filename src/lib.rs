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

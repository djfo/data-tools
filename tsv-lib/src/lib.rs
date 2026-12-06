//! TSV reading and writing helpers: field escaping, row/grid rendering,
//! and a header-based table reader with column access by index or name.

use std::io::Read;
use std::path::Path;

use core::{Error, NonEmpty};

/// Backslash-escape a field so it contains no raw backslash, tab, CR or LF.
pub fn escape_cell(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    for c in cell.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

/// Unescape a field produced by [`escape_cell`]: `\\`, `\t`, `\n` and `\r`
/// become the corresponding characters again. Any other `\x` sequence is
/// kept literally, as is a trailing lone backslash.
pub fn unescape_cell(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    let mut chars = cell.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Render one row as a TSV line (with trailing newline), keeping only
/// `columns` (zero-based) when given. When `escape` is set, fields are
/// backslash-escaped via [`escape_cell`].
pub fn to_tsv_line(row: &[String], columns: Option<&[usize]>, escape: bool) -> String {
    let cells: Vec<&str> = match columns {
        None => row.iter().map(String::as_str).collect(),
        Some(cols) => cols
            .iter()
            .map(|&i| row.get(i).map(String::as_str).unwrap_or(""))
            .collect(),
    };
    let mut out = String::new();
    let mut first = true;
    for cell in cells {
        if !first {
            out.push('\t');
        }
        first = false;
        if escape {
            out.push_str(&escape_cell(cell));
        } else {
            out.push_str(cell);
        }
    }
    out.push('\n');
    out
}

/// Render a grid as TSV, keeping only `columns` (zero-based) when given.
/// When `escape` is set, fields are backslash-escaped via [`escape_cell`].
pub fn to_tsv(rows: &[Vec<String>], columns: Option<&[usize]>, escape: bool) -> String {
    rows.iter()
        .map(|row| to_tsv_line(row, columns, escape))
        .collect()
}

/// A column selector: zero-based index or a header name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnRef {
    Index(usize),
    Name(String),
}

impl ColumnRef {
    /// Parse a selector string: a non-negative integer is a zero-based
    /// column index, anything else is a header name.
    pub fn parse(spec: &str) -> Self {
        match spec.parse::<usize>() {
            Ok(i) => ColumnRef::Index(i),
            Err(_) => ColumnRef::Name(spec.to_string()),
        }
    }
}

/// Split one TSV line into fields, optionally unescaping each field.
fn split_line(line: &str, unescape: bool) -> Vec<String> {
    line.split('\t')
        .map(|field| {
            if unescape {
                unescape_cell(field)
            } else {
                field.to_string()
            }
        })
        .collect()
}

/// A TSV table with a header row.
#[derive(Debug, Clone)]
pub struct Table {
    pub header: NonEmpty<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// Parse TSV text; the first line is the header row, which must contain
    /// at least one column. When `unescape` is set, fields are unescaped
    /// via [`unescape_cell`], so output of `xlsx -e` is consumable. Short
    /// rows are kept as-is.
    pub fn parse(content: &str, unescape: bool) -> Result<Self, Error> {
        let mut lines = content.lines();
        let header = match lines.next() {
            Some(line) => split_line(line, unescape),
            None => {
                return Err(Error::EmptyList("TSV input has no header row".to_string()));
            }
        };
        let header = NonEmpty::new(header)
            .map_err(|_| Error::EmptyList("TSV header row is empty".to_string()))?;
        let rows = lines.map(|line| split_line(line, unescape)).collect();
        Ok(Table { header, rows })
    }

    /// Read and parse a TSV file from `path`; see [`Table::parse`].
    pub fn read(path: &Path, unescape: bool) -> Result<Self, Error> {
        let mut content = String::new();
        std::fs::File::open(path)?.read_to_string(&mut content)?;
        Self::parse(&content, unescape)
    }

    /// Header names that occur more than once, in header order. Lookups
    /// resolve to the first occurrence, so callers may warn about these.
    pub fn duplicate_headers(&self) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let mut duplicated = std::collections::HashSet::new();
        for name in self.header.iter() {
            if !seen.insert(name) {
                duplicated.insert(name);
            }
        }
        let mut result: Vec<String> = Vec::new();
        for name in self.header.iter() {
            if duplicated.contains(name) && !result.contains(name) {
                result.push(name.clone());
            }
        }
        result
    }

    /// Resolve a column selector to a zero-based index. Names match the
    /// header (first occurrence wins); indices must be within the header.
    pub fn resolve(&self, col: &ColumnRef) -> Result<usize, Error> {
        match col {
            ColumnRef::Index(i) => {
                if *i < self.header.len() {
                    Ok(*i)
                } else {
                    Err(Error::InvalidColumn(i.to_string()))
                }
            }
            ColumnRef::Name(name) => self
                .header
                .iter()
                .position(|h| h == name)
                .ok_or_else(|| Error::InvalidColumn(name.clone())),
        }
    }

    /// The data row at `index`, if present.
    pub fn row(&self, index: usize) -> Option<&[String]> {
        self.rows.get(index).map(Vec::as_slice)
    }

    /// Iterate over the data rows with their zero-based index.
    pub fn rows(&self) -> impl Iterator<Item = (usize, &[String])> {
        self.rows.iter().enumerate().map(|(i, r)| (i, r.as_slice()))
    }

    /// The cell at data row `row` and column `col`; missing cells in
    /// ragged rows read as "".
    pub fn cell(&self, row: usize, col: &ColumnRef) -> Result<&str, Error> {
        let i = self.resolve(col)?;
        Ok(self
            .rows
            .get(row)
            .and_then(|r| r.get(i))
            .map(String::as_str)
            .unwrap_or(""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_cell_escapes_specials() {
        assert_eq!(escape_cell("a\tb\\c\nd\r"), "a\\tb\\\\c\\nd\\r");
        assert_eq!(escape_cell("plain"), "plain");
    }

    #[test]
    fn unescape_cell_roundtrips_escape_cell() {
        let original = "a\tb\\c\nd\re";
        assert_eq!(unescape_cell(&escape_cell(original)), original);
        assert_eq!(unescape_cell(&escape_cell("plain")), "plain");
    }

    #[test]
    fn unescape_cell_keeps_unknown_escapes_literally() {
        assert_eq!(unescape_cell("a\\xb\\"), "a\\xb\\");
        assert_eq!(unescape_cell("\\t\\n\\r\\\\"), "\t\n\r\\");
    }

    #[test]
    fn to_tsv_without_selection() {
        let rows = vec![
            vec!["a".to_string(), "b".to_string()],
            vec!["1".to_string(), "2".to_string()],
        ];
        assert_eq!(to_tsv(&rows, None, false), "a\tb\n1\t2\n");
    }

    #[test]
    fn to_tsv_with_selection_reorders() {
        let rows = vec![
            vec!["a".to_string(), "b".to_string(), "c".to_string()],
            vec!["1".to_string(), "2".to_string(), "3".to_string()],
        ];
        assert_eq!(to_tsv(&rows, Some(&[2, 0]), false), "c\ta\n3\t1\n");
    }

    #[test]
    fn to_tsv_missing_column_is_empty() {
        let rows = vec![vec!["a".to_string()]];
        assert_eq!(to_tsv(&rows, Some(&[0, 5]), false), "a\t\n");
    }

    #[test]
    fn to_tsv_escape_keeps_one_record_per_line() {
        let rows = vec![vec!["x\ny".to_string(), "a\tb".to_string()]];
        assert_eq!(to_tsv(&rows, None, true), "x\\ny\ta\\tb\n");
        assert_eq!(to_tsv(&rows, None, false), "x\ny\ta\tb\n");
    }

    #[test]
    fn to_tsv_line_renders_single_row() {
        let row = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        assert_eq!(to_tsv_line(&row, None, false), "a\tb\tc\n");
        assert_eq!(to_tsv_line(&row, Some(&[2, 0]), false), "c\ta\n");
        assert_eq!(to_tsv_line(&row, Some(&[0, 9]), false), "a\t\n");
    }

    #[test]
    fn to_tsv_line_escapes_when_asked() {
        let row = vec!["x\ny".to_string(), "a\tb".to_string()];
        assert_eq!(to_tsv_line(&row, None, true), "x\\ny\ta\\tb\n");
        assert_eq!(to_tsv_line(&row, None, false), "x\ny\ta\tb\n");
    }

    #[test]
    fn column_ref_parse_distinguishes_index_and_name() {
        assert_eq!(ColumnRef::parse("0"), ColumnRef::Index(0));
        assert_eq!(ColumnRef::parse("12"), ColumnRef::Index(12));
        assert_eq!(
            ColumnRef::parse("city"),
            ColumnRef::Name("city".to_string())
        );
        assert_eq!(
            ColumnRef::parse("1a"),
            ColumnRef::Name("1a".to_string())
        );
    }

    #[test]
    fn table_parse_splits_header_and_rows() {
        let t = Table::parse("street\tcity\nStephansplatz 1\tWien\n", false).unwrap();
        assert_eq!(t.header.to_vec(), vec!["street", "city"]);
        assert_eq!(t.rows, vec![vec!["Stephansplatz 1", "Wien"]]);
        assert_eq!(t.rows().count(), 1);
    }

    #[test]
    fn table_parse_unescapes_fields_when_asked() {
        let t = Table::parse("name\tnote\na\\tb\tx\\ny\n", true).unwrap();
        assert_eq!(t.rows[0], vec!["a\tb", "x\ny"]);
        let raw = Table::parse("a\\tb\n", false).unwrap();
        assert_eq!(raw.header.to_vec(), vec!["a\\tb"]);
    }

    #[test]
    fn table_parse_handles_crlf_and_empty_input() {
        let t = Table::parse("a\tb\r\n1\t2\r\n", false).unwrap();
        assert_eq!(t.header.to_vec(), vec!["a", "b"]);
        assert_eq!(t.rows, vec![vec!["1", "2"]]);
        assert!(Table::parse("", false).is_err());
    }

    #[test]
    fn table_resolve_by_name_and_index() {
        let t = Table::parse("street\tcity\tzip\n", false).unwrap();
        assert_eq!(t.resolve(&ColumnRef::parse("city")).unwrap(), 1);
        assert_eq!(t.resolve(&ColumnRef::parse("2")).unwrap(), 2);
    }

    #[test]
    fn table_resolve_first_occurrence_wins_on_duplicate_names() {
        let t = Table::parse("city\tcity\nA\tB\n", false).unwrap();
        assert_eq!(t.resolve(&ColumnRef::parse("city")).unwrap(), 0);
    }

    #[test]
    fn table_resolve_rejects_unknown_name_and_out_of_range_index() {
        let t = Table::parse("a\tb\n", false).unwrap();
        assert!(t.resolve(&ColumnRef::parse("c")).is_err());
        assert!(t.resolve(&ColumnRef::parse("2")).is_err());
        assert!(t.resolve(&ColumnRef::parse("99")).is_err());
    }

    #[test]
    fn table_cell_reads_missing_cells_in_ragged_rows_as_empty() {
        let t = Table::parse("a\tb\tc\n1\n", false).unwrap();
        assert_eq!(t.cell(0, &ColumnRef::parse("a")).unwrap(), "1");
        assert_eq!(t.cell(0, &ColumnRef::parse("c")).unwrap(), "");
        assert_eq!(t.row(1), None);
    }

    #[test]
    fn table_rows_iterates_with_indices() {
        let t = Table::parse("a\n1\n2\n3\n", false).unwrap();
        let collected: Vec<(usize, &[String])> = t.rows().collect();
        assert_eq!(collected.len(), 3);
        assert_eq!(collected[2], (2, &["3".to_string()][..]));
    }

    #[test]
    fn table_duplicate_headers_reports_each_once_in_order() {
        let t = Table::parse("b\ta\tb\ta\tc\n", false).unwrap();
        assert_eq!(t.duplicate_headers(), vec!["b", "a"]);
        let t = Table::parse("a\tb\tc\n", false).unwrap();
        assert!(t.duplicate_headers().is_empty());
    }

    #[test]
    fn table_read_missing_file_is_io_error() {
        let result = Table::read(Path::new("does-not-exist.tsv"), false);
        assert!(matches!(result, Err(Error::Io(_))));
    }
}

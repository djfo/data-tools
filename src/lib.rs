//! Core logic for the `data` command-line tools.

use std::fmt;
use std::io::Read;
use std::path::Path;

use calamine::{open_workbook, Reader};
use serde::Deserialize;

/// Errors produced by the conversion.
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Spreadsheet(String),
    InvalidColumn(String),
    InvalidAlignment(String),
    Http(String),
    Json(String),
    EmptyList(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "I/O error: {e}"),
            Error::Spreadsheet(m) => write!(f, "spreadsheet error: {m}"),
            Error::InvalidColumn(c) => write!(f, "invalid column reference: {c:?}"),
            Error::InvalidAlignment(m) => write!(f, "invalid alignment: {m}"),
            Error::Http(m) => write!(f, "HTTP error: {m}"),
            Error::Json(m) => write!(f, "JSON error: {m}"),
            Error::EmptyList(m) => write!(f, "{m}"),
        }
    }
}

/// A vector with at least one element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonEmpty<T> {
    pub head: T,
    pub tail: Vec<T>,
}

impl<T> NonEmpty<T> {
    /// Wrap a vector, failing with [`Error::EmptyList`] when it is empty.
    pub fn new(v: Vec<T>) -> Result<Self, Error> {
        let mut iter = v.into_iter();
        match iter.next() {
            Some(head) => Ok(NonEmpty {
                head,
                tail: iter.collect(),
            }),
            None => Err(Error::EmptyList("list must not be empty".to_string())),
        }
    }

    /// Iterate over all elements, head first.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        std::iter::once(&self.head).chain(&self.tail)
    }

    /// The number of elements; always at least 1.
    pub fn len(&self) -> usize {
        1 + self.tail.len()
    }

    /// Always `false`; a [`NonEmpty`] has at least one element.
    pub fn is_empty(&self) -> bool {
        false
    }
}

impl<T: Clone> NonEmpty<T> {
    /// All elements as a vector, head first.
    pub fn to_vec(&self) -> Vec<T> {
        self.iter().cloned().collect()
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Convert an Excel column reference ("A", "b", "AA") to a zero-based index.
pub fn column_index(reference: &str) -> Option<usize> {
    if reference.is_empty() {
        return None;
    }
    let mut index: usize = 0;
    for c in reference.chars() {
        if !c.is_ascii_alphabetic() {
            return None;
        }
        index = index
            .checked_mul(26)?
            .checked_add(c.to_ascii_uppercase() as usize - 'A' as usize + 1)?;
    }
    Some(index - 1)
}

/// Convert a zero-based column index to its Excel column name.
pub fn column_name(index: usize) -> String {
    let mut name = String::new();
    let mut n = index + 1;
    while n > 0 {
        name.insert(0, (b'A' + ((n - 1) % 26) as u8) as char);
        n = (n - 1) / 26;
    }
    name
}

/// Parse one comma-separated item of a column spec: a single column ("A", "b")
/// or an inclusive range ("A:D", "AA:AZ"), expanded to zero-based indices.
/// The colon matches Excel's own range operator (e.g. `A:D`).
fn parse_column_item(item: &str) -> Result<Vec<usize>, Error> {
    let invalid = || Error::InvalidColumn(item.to_string());
    let (start_ref, end_ref) = if let Some((a, b)) = item.split_once(':') {
        (a, b)
    } else {
        return Ok(vec![
            column_index(item).ok_or_else(invalid)?,
        ]);
    };
    let start = column_index(start_ref).ok_or_else(invalid)?;
    let end = column_index(end_ref).ok_or_else(invalid)?;
    if start > end {
        return Err(invalid());
    }
    Ok((start..=end).collect())
}

/// Parse a comma-separated list of Excel column references and ranges
/// (e.g. "A:D,P,Q,AA:AZ") into zero-based indices, in the given order.
/// The list must contain at least one column.
pub fn parse_columns(spec: &str) -> Result<NonEmpty<usize>, Error> {
    let mut columns = Vec::new();
    for item in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        columns.extend(parse_column_item(item)?);
    }
    NonEmpty::new(columns).map_err(|_| Error::EmptyList(format!("empty column list: {spec:?}")))
}

/// Read the first worksheet of the Excel document at `path` as a grid of strings.
pub fn read_first_sheet(path: &Path) -> Result<Vec<Vec<String>>, Error> {
    let mut workbook: calamine::Xlsx<std::io::BufReader<std::fs::File>> =
        open_workbook(path).map_err(|e: calamine::XlsxError| Error::Spreadsheet(e.to_string()))?;
    let range = workbook
        .worksheet_range_at(0)
        .ok_or_else(|| Error::Spreadsheet("workbook has no worksheets".to_string()))?
        .map_err(|e| Error::Spreadsheet(e.to_string()))?;
    Ok(range
        .rows()
        .map(|row| row.iter().map(|cell| cell.to_string()).collect())
        .collect())
}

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

/// Column alignment in a Markdown table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    Left,
    Right,
    Center,
    Default,
}

/// Parse an alignment spec with one character per column: `l` left, `r` right,
/// `c` center, `-` default (e.g. "llrc" = left, left, right, center).
pub fn parse_alignment(spec: &str) -> Result<Vec<Alignment>, Error> {
    spec.chars()
        .map(|c| match c {
            'l' | 'L' => Ok(Alignment::Left),
            'r' | 'R' => Ok(Alignment::Right),
            'c' | 'C' => Ok(Alignment::Center),
            '-' => Ok(Alignment::Default),
            _ => Err(Error::InvalidAlignment(format!(
                "{c:?} (expected l, r, c or -)"
            ))),
        })
        .collect()
}

/// Escape a cell for a Markdown table: `|` becomes `\|` and line breaks
/// become `<br>` so the table structure survives.
pub fn md_escape(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    for c in cell.chars() {
        match c {
            '|' => out.push_str("\\|"),
            '\n' => out.push_str("<br>"),
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

/// The Markdown separator cell (`:---`, `---:`, `:--:` or `---`) for a column
/// of the given display width and alignment; at least 3 characters wide.
fn separator_cell(width: usize, align: Alignment) -> String {
    let w = width.max(3);
    match align {
        Alignment::Left => format!(":{}", "-".repeat(w - 1)),
        Alignment::Right => format!("{}:", "-".repeat(w - 1)),
        Alignment::Center => format!(":{}:", "-".repeat(w - 2)),
        Alignment::Default => "-".repeat(w),
    }
}

/// Pad a cell to the column's display width, honoring the alignment.
fn pad_cell(cell: &str, width: usize, align: Alignment) -> String {
    let total = width.saturating_sub(cell.chars().count());
    match align {
        Alignment::Right => format!("{}{cell}", " ".repeat(total)),
        Alignment::Center => {
            let left = total / 2;
            format!("{}{}{}", " ".repeat(left), cell, " ".repeat(total - left))
        }
        Alignment::Left | Alignment::Default => format!("{cell}{}", " ".repeat(total)),
    }
}

/// Render a grid as a Markdown table; the first row is the header.
/// `alignments` applies per column, missing entries are [`Alignment::Default`].
/// Short rows are padded with empty cells; cells are escaped via [`md_escape`].
pub fn to_markdown(rows: &[Vec<String>], alignments: &[Alignment]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let align = |i: usize| alignments.get(i).copied().unwrap_or(Alignment::Default);
    let widths: Vec<usize> = (0..ncols)
        .map(|i| {
            rows.iter()
                .map(|row| {
                    row.get(i)
                        .map(|c| md_escape(c).chars().count())
                        .unwrap_or(0)
                })
                .max()
                .unwrap_or(0)
                .max(3)
        })
        .collect();
    let render_row = |row: &[String], out: &mut String| {
        let cells: Vec<String> = (0..ncols)
            .map(|i| {
                let raw = row.get(i).map(String::as_str).unwrap_or("");
                pad_cell(&md_escape(raw), widths[i], align(i))
            })
            .collect();
        out.push_str("| ");
        out.push_str(&cells.join(" | "));
        out.push_str(" |\n");
    };
    let mut out = String::new();
    render_row(&rows[0], &mut out);
    let seps: Vec<String> = (0..ncols)
        .map(|i| separator_cell(widths[i], align(i)))
        .collect();
    out.push_str("| ");
    out.push_str(&seps.join(" | "));
    out.push_str(" |\n");
    for row in &rows[1..] {
        render_row(row, &mut out);
    }
    out
}

/// A structured address query for Nominatim's `/search` endpoint.
/// Only the fields that are set are sent as query parameters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StructuredQuery {
    pub street: Option<String>,
    pub city: Option<String>,
    pub county: Option<String>,
    pub state: Option<String>,
    pub country: Option<String>,
    pub postalcode: Option<String>,
    pub countrycode: Option<String>,
}

impl StructuredQuery {
    /// True when no field is set.
    pub fn is_empty(&self) -> bool {
        self.street.is_none()
            && self.city.is_none()
            && self.county.is_none()
            && self.state.is_none()
            && self.country.is_none()
            && self.postalcode.is_none()
            && self.countrycode.is_none()
    }
}

/// A geocoding query for Nominatim's `/search` endpoint: either a free-form
/// query (`q=`) or a structured address query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GeoQuery {
    /// Free-form query, sent as `q=`.
    FreeForm(String),
    /// Structured address query (street, city, country, ...).
    Structured(StructuredQuery),
}

impl GeoQuery {
    /// The query parameters for the `/search` endpoint (without `format`
    /// and `limit`), in a stable order. Only set fields are included.
    pub fn params(&self) -> Vec<(&'static str, &str)> {
        match self {
            GeoQuery::FreeForm(q) => vec![("q", q.as_str())],
            GeoQuery::Structured(s) => {
                let fields: [(&'static str, &Option<String>); 7] = [
                    ("street", &s.street),
                    ("city", &s.city),
                    ("county", &s.county),
                    ("state", &s.state),
                    ("country", &s.country),
                    ("postalcode", &s.postalcode),
                    ("countrycode", &s.countrycode),
                ];
                fields
                    .into_iter()
                    .filter_map(|(k, v)| v.as_ref().map(|v| (k, v.as_str())))
                    .collect()
            }
        }
    }
}

/// One result of a Nominatim `/search` call (`format=jsonv2`).
/// `lat`/`lon` are strings in the API response; optional fields are absent
/// for some result types.
#[derive(Debug, Clone, Deserialize)]
pub struct GeoResult {
    pub lat: String,
    pub lon: String,
    pub display_name: String,
    #[serde(default)]
    pub osm_type: Option<String>,
    #[serde(default)]
    pub osm_id: Option<u64>,
    #[serde(rename = "class", alias = "category", default)]
    pub class: Option<String>,
    #[serde(rename = "type", default)]
    pub r#type: Option<String>,
    #[serde(default)]
    pub importance: Option<f64>,
}

/// Parse the JSON array returned by Nominatim's `/search` endpoint.
pub fn parse_geo_results(body: &str) -> Result<Vec<GeoResult>, Error> {
    serde_json::from_str(body).map_err(|e| Error::Json(e.to_string()))
}

/// The TSV header for geocoding results.
pub const GEO_HEADER: &str =
    "lat\tlon\tosm_type\tosm_id\tclass\ttype\timportance\tdisplay_name";

/// A column that can be appended to input rows in batch mode: the outcome
/// (`status`, `error`) or a field of the Nominatim result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeoColumn {
    Status,
    Error,
    Lat,
    Lon,
    OsmType,
    OsmId,
    Class,
    Type,
    Importance,
    DisplayName,
}

impl GeoColumn {
    /// All selectable columns, in a stable order.
    pub fn all() -> &'static [GeoColumn] {
        &[
            GeoColumn::Status,
            GeoColumn::Error,
            GeoColumn::Lat,
            GeoColumn::Lon,
            GeoColumn::OsmType,
            GeoColumn::OsmId,
            GeoColumn::Class,
            GeoColumn::Type,
            GeoColumn::Importance,
            GeoColumn::DisplayName,
        ]
    }

    /// Parse a column name (as returned by [`GeoColumn::name`]).
    pub fn parse(name: &str) -> Option<GeoColumn> {
        Self::all().iter().copied().find(|c| c.name() == name)
    }

    /// The column's header name.
    pub fn name(self) -> &'static str {
        match self {
            GeoColumn::Status => "status",
            GeoColumn::Error => "error",
            GeoColumn::Lat => "lat",
            GeoColumn::Lon => "lon",
            GeoColumn::OsmType => "osm_type",
            GeoColumn::OsmId => "osm_id",
            GeoColumn::Class => "class",
            GeoColumn::Type => "type",
            GeoColumn::Importance => "importance",
            GeoColumn::DisplayName => "display_name",
        }
    }

    /// The cell value in an augmented row; result fields are empty when
    /// `result` is None (error or skipped rows).
    fn cell(self, status: &str, error: &str, result: Option<&GeoResult>) -> String {
        match self {
            GeoColumn::Status => status.to_string(),
            GeoColumn::Error => error.to_string(),
            GeoColumn::Lat => result.map(|r| r.lat.clone()).unwrap_or_default(),
            GeoColumn::Lon => result.map(|r| r.lon.clone()).unwrap_or_default(),
            GeoColumn::OsmType => result.and_then(|r| r.osm_type.clone()).unwrap_or_default(),
            GeoColumn::OsmId => result
                .and_then(|r| r.osm_id)
                .map(|v| v.to_string())
                .unwrap_or_default(),
            GeoColumn::Class => result.and_then(|r| r.class.clone()).unwrap_or_default(),
            GeoColumn::Type => result.and_then(|r| r.r#type.clone()).unwrap_or_default(),
            GeoColumn::Importance => result
                .and_then(|r| r.importance)
                .map(|v| v.to_string())
                .unwrap_or_default(),
            GeoColumn::DisplayName => result
                .map(|r| r.display_name.clone())
                .unwrap_or_default(),
        }
    }
}

/// Columns appended to each input row by default in batch mode.
pub const GEO_DEFAULT_COLUMNS: &[GeoColumn] =
    &[GeoColumn::Status, GeoColumn::Lat, GeoColumn::Lon];

/// Render one geocoding result as a TSV line (with trailing newline).
/// When `row` is given, it is prepended as the first column (the zero-based
/// data row of the input table in batch mode). Fields are backslash-escaped
/// via [`escape_cell`] so each record stays on one line.
pub fn geo_result_line(r: &GeoResult, row: Option<usize>) -> String {
    let opt = |v: &Option<String>| v.clone().unwrap_or_default();
    let mut cells = match row {
        Some(i) => vec![i.to_string()],
        None => Vec::new(),
    };
    cells.extend([
        r.lat.clone(),
        r.lon.clone(),
        opt(&r.osm_type),
        r.osm_id.map(|v| v.to_string()).unwrap_or_default(),
        opt(&r.class),
        opt(&r.r#type),
        r.importance.map(|v| v.to_string()).unwrap_or_default(),
        r.display_name.clone(),
    ]);
    let escaped: Vec<String> = cells.iter().map(|c| escape_cell(c)).collect();
    let mut out = escaped.join("\t");
    out.push('\n');
    out
}

/// Render geocoding results as TSV with a header row. Fields are
/// backslash-escaped via [`escape_cell`] so each record stays on one line.
pub fn geo_results_to_tsv(results: &[GeoResult]) -> String {
    let mut out = String::from(GEO_HEADER);
    out.push('\n');
    for r in results {
        out.push_str(&geo_result_line(r, None));
    }
    out
}

/// Render one augmented batch row as a TSV line: the input fields followed
/// by the selected columns. On error or skipped rows `result` is None and
/// the result columns are empty. Fields are backslash-escaped via
/// [`escape_cell`] when `escape` is set.
pub fn geo_augmented_line(
    input: &[String],
    status: &str,
    error: &str,
    result: Option<&GeoResult>,
    columns: &NonEmpty<GeoColumn>,
    escape: bool,
) -> String {
    let mut cells: Vec<String> = input.to_vec();
    cells.extend(columns.iter().map(|c| c.cell(status, error, result)));
    let mut out = String::new();
    let mut first = true;
    for cell in &cells {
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

/// Per-field column selectors mapping table rows to geocoding queries.
#[derive(Debug, Clone, Default)]
pub struct ColumnMapping {
    pub q: Option<ColumnRef>,
    pub street: Option<ColumnRef>,
    pub city: Option<ColumnRef>,
    pub county: Option<ColumnRef>,
    pub state: Option<ColumnRef>,
    pub country: Option<ColumnRef>,
    pub postalcode: Option<ColumnRef>,
    pub countrycode: Option<ColumnRef>,
}

impl ColumnMapping {
    /// True when no field is mapped.
    pub fn is_empty(&self) -> bool {
        self.q.is_none()
            && self.street.is_none()
            && self.city.is_none()
            && self.county.is_none()
            && self.state.is_none()
            && self.country.is_none()
            && self.postalcode.is_none()
            && self.countrycode.is_none()
    }

    /// Build the [`GeoQuery`] for data row `row`. Empty cells become unset
    /// fields; a non-empty `q` cell yields a free-form query. The caller
    /// decides how to handle a structured query whose fields are all unset.
    pub fn query(&self, table: &Table, row: usize) -> Result<GeoQuery, Error> {
        let field = |col: &Option<ColumnRef>| -> Result<Option<String>, Error> {
            match col {
                None => Ok(None),
                Some(c) => {
                    let v = table.cell(row, c)?;
                    Ok(if v.is_empty() { None } else { Some(v.to_string()) })
                }
            }
        };
        if let Some(q) = &self.q {
            let v = table.cell(row, q)?;
            if !v.is_empty() {
                return Ok(GeoQuery::FreeForm(v.to_string()));
            }
        }
        let structured = StructuredQuery {
            street: field(&self.street)?,
            city: field(&self.city)?,
            county: field(&self.county)?,
            state: field(&self.state)?,
            country: field(&self.country)?,
            postalcode: field(&self.postalcode)?,
            countrycode: field(&self.countrycode)?,
        };
        Ok(GeoQuery::Structured(structured))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_index_single_letters() {
        assert_eq!(column_index("A"), Some(0));
        assert_eq!(column_index("B"), Some(1));
        assert_eq!(column_index("Z"), Some(25));
        assert_eq!(column_index("a"), Some(0));
    }

    #[test]
    fn column_index_multi_letters() {
        assert_eq!(column_index("AA"), Some(26));
        assert_eq!(column_index("AB"), Some(27));
        assert_eq!(column_index("AZ"), Some(51));
        assert_eq!(column_index("BA"), Some(52));
    }

    #[test]
    fn column_index_rejects_invalid() {
        assert_eq!(column_index(""), None);
        assert_eq!(column_index("1"), None);
        assert_eq!(column_index("A1"), None);
        assert_eq!(column_index(" A"), None);
    }

    #[test]
    fn column_name_single_and_multi_letters() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(27), "AB");
        assert_eq!(column_name(51), "AZ");
        assert_eq!(column_name(52), "BA");
    }

    #[test]
    fn column_name_is_inverse_of_column_index() {
        for s in ["A", "B", "Z", "AA", "AZ", "BA", "ZZ", "AAA"] {
            assert_eq!(column_name(column_index(s).unwrap()), s);
        }
    }

    #[test]
    fn nonempty_wraps_only_non_empty_vectors() {
        assert!(NonEmpty::new(Vec::<usize>::new()).is_err());
        let ne = NonEmpty::new(vec![1, 2, 3]).unwrap();
        assert_eq!(ne.head, 1);
        assert_eq!(ne.tail, vec![2, 3]);
        assert_eq!(ne.len(), 3);
        assert_eq!(ne.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(ne.to_vec(), vec![1, 2, 3]);
    }

    #[test]
    fn parse_columns_splits_and_trims() {
        assert_eq!(parse_columns("A, C ,e").unwrap().to_vec(), vec![0, 2, 4]);
        assert!(parse_columns("A,,B").is_ok());
        assert!(parse_columns("A,x1").is_err());
        assert!(parse_columns("").is_err());
        assert!(parse_columns(" , ,").is_err());
    }

    #[test]
    fn parse_columns_expands_colon_range() {
        assert_eq!(parse_columns("A:D").unwrap().to_vec(), vec![0, 1, 2, 3]);
        assert_eq!(parse_columns("B:C").unwrap().to_vec(), vec![1, 2]);
        assert_eq!(parse_columns("Y:AA").unwrap().to_vec(), vec![24, 25, 26]);
        assert_eq!(parse_columns("AA:AZ").unwrap().to_vec(), (26..=51).collect::<Vec<_>>());
        assert_eq!(parse_columns("A:A").unwrap().to_vec(), vec![0]);
    }

    #[test]
    fn parse_columns_mixes_ranges_and_names() {
        assert_eq!(
            parse_columns("A:D,P,Q,AA:AZ").unwrap().to_vec(),
            [vec![0, 1, 2, 3], vec![15, 16], (26..=51).collect::<Vec<_>>()].concat()
        );
        assert_eq!(parse_columns("C,A:B").unwrap().to_vec(), vec![2, 0, 1]);
    }

    #[test]
    fn parse_columns_rejects_invalid_ranges() {
        assert!(parse_columns("D:A").is_err());
        assert!(parse_columns("A:").is_err());
        assert!(parse_columns(":D").is_err());
        assert!(parse_columns("A:1").is_err());
        assert!(parse_columns("A:B:C").is_err());
        assert!(parse_columns("A:B,x1").is_err());
        assert!(parse_columns("A..D").is_err());
        assert!(parse_columns("AA-AZ").is_err());
    }

    #[test]
    fn escape_cell_escapes_specials() {
        assert_eq!(escape_cell("a\tb\\c\nd\r"), "a\\tb\\\\c\\nd\\r");
        assert_eq!(escape_cell("plain"), "plain");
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
    fn parse_alignment_maps_chars() {
        assert_eq!(
            parse_alignment("llrc").unwrap(),
            vec![
                Alignment::Left,
                Alignment::Left,
                Alignment::Right,
                Alignment::Center
            ]
        );
        assert_eq!(
            parse_alignment("L-R").unwrap(),
            vec![Alignment::Left, Alignment::Default, Alignment::Right]
        );
        assert_eq!(parse_alignment("").unwrap(), Vec::<Alignment>::new());
    }

    #[test]
    fn parse_alignment_rejects_invalid_chars() {
        assert!(parse_alignment("lx").is_err());
        assert!(parse_alignment("l r").is_err());
    }

    #[test]
    fn md_escape_escapes_pipes_and_newlines() {
        assert_eq!(md_escape("a|b\nc\rd"), "a\\|b<br>cd");
        assert_eq!(md_escape("plain"), "plain");
    }

    #[test]
    fn to_markdown_renders_aligned_table() {
        let rows = vec![
            vec![
                "Name".to_string(),
                "Age".to_string(),
                "Score".to_string(),
                "City".to_string(),
            ],
            vec![
                "Anna".to_string(),
                "34".to_string(),
                "91.5".to_string(),
                "Wien".to_string(),
            ],
            vec![
                "Bob".to_string(),
                "28".to_string(),
                "77".to_string(),
                "Berlin".to_string(),
            ],
        ];
        let align = parse_alignment("llrc").unwrap();
        assert_eq!(
            to_markdown(&rows, &align),
            "| Name | Age | Score |  City  |\n\
             | :--- | :-- | ----: | :----: |\n\
             | Anna | 34  |  91.5 |  Wien  |\n\
             | Bob  | 28  |    77 | Berlin |\n"
        );
    }

    #[test]
    fn to_markdown_default_alignment_uses_plain_dashes() {
        let rows = vec![
            vec!["a".to_string(), "bb".to_string()],
            vec!["1".to_string(), "2".to_string()],
        ];
        assert_eq!(
            to_markdown(&rows, &[]),
            "| a   | bb  |\n| --- | --- |\n| 1   | 2   |\n"
        );
    }

    #[test]
    fn to_markdown_escapes_pipes() {
        let rows = vec![vec!["x|y".to_string(), "z".to_string()]];
        assert_eq!(to_markdown(&rows, &[]), "| x\\|y | z   |\n| ---- | --- |\n");
    }

    #[test]
    fn to_markdown_pads_ragged_rows() {
        let rows = vec![
            vec!["a".to_string(), "b".to_string()],
            vec!["1".to_string()],
        ];
        assert_eq!(
            to_markdown(&rows, &[]),
            "| a   | b   |\n| --- | --- |\n| 1   |     |\n"
        );
    }

    #[test]
    fn to_markdown_empty_input_is_empty() {
        assert_eq!(to_markdown(&[], &[]), "");
    }

    #[test]
    fn geo_query_free_form_params() {
        let q = GeoQuery::FreeForm("Stephansdom, Wien".to_string());
        assert_eq!(q.params(), vec![("q", "Stephansdom, Wien")]);
    }

    #[test]
    fn geo_query_structured_params_only_set_fields() {
        let mut s = StructuredQuery::default();
        assert!(s.is_empty());
        s.city = Some("Wien".to_string());
        s.countrycode = Some("at".to_string());
        s.street = Some("Stephansplatz 1".to_string());
        assert!(!s.is_empty());
        let q = GeoQuery::Structured(s);
        assert_eq!(
            q.params(),
            vec![
                ("street", "Stephansplatz 1"),
                ("city", "Wien"),
                ("countrycode", "at")
            ]
        );
    }

    #[test]
    fn parse_geo_results_parses_jsonv2_array() {
        let body = r#"[
            {
                "place_id": 235277,
                "osm_type": "relation",
                "osm_id": 78251,
                "lat": "48.2083047",
                "lon": "16.3730812",
                "class": "place",
                "type": "city",
                "importance": 0.81,
                "display_name": "Vienna, Austria"
            },
            {
                "place_id": 1,
                "lat": "48.2",
                "lon": "16.37",
                "display_name": "Wien"
            }
        ]"#;
        let results = parse_geo_results(body).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].lat, "48.2083047");
        assert_eq!(results[0].lon, "16.3730812");
        assert_eq!(results[0].osm_type.as_deref(), Some("relation"));
        assert_eq!(results[0].osm_id, Some(78251));
        assert_eq!(results[0].class.as_deref(), Some("place"));
        assert_eq!(results[0].r#type.as_deref(), Some("city"));
        assert_eq!(results[0].importance, Some(0.81));
        assert_eq!(results[0].display_name, "Vienna, Austria");
        assert_eq!(results[1].display_name, "Wien");
        assert_eq!(results[1].osm_type, None);
        assert_eq!(results[1].importance, None);
    }

    #[test]
    fn parse_geo_results_accepts_legacy_category_field() {
        let body = r#"[{"lat": "1", "lon": "2", "display_name": "x", "category": "amenity", "type": "cafe"}]"#;
        let results = parse_geo_results(body).unwrap();
        assert_eq!(results[0].class.as_deref(), Some("amenity"));
    }

    #[test]
    fn parse_geo_results_rejects_invalid_json() {
        assert!(parse_geo_results("not json").is_err());
        assert!(parse_geo_results(r#"{"lat": "1"}"#).is_err());
    }

    #[test]
    fn geo_results_to_tsv_renders_header_and_rows() {
        let results = vec![GeoResult {
            lat: "48.2083047".to_string(),
            lon: "16.3730812".to_string(),
            display_name: "Vienna, Wien\tAustria".to_string(),
            osm_type: Some("relation".to_string()),
            osm_id: Some(78251),
            class: Some("place".to_string()),
            r#type: Some("city".to_string()),
            importance: Some(0.81),
        }];
        assert_eq!(
            geo_results_to_tsv(&results),
            "lat\tlon\tosm_type\tosm_id\tclass\ttype\timportance\tdisplay_name\n\
             48.2083047\t16.3730812\trelation\t78251\tplace\tcity\t0.81\tVienna, Wien\\tAustria\n"
        );
    }

    #[test]
    fn geo_results_to_tsv_empty_results_is_header_only() {
        assert_eq!(
            geo_results_to_tsv(&[]),
            "lat\tlon\tosm_type\tosm_id\tclass\ttype\timportance\tdisplay_name\n"
        );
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
    fn geo_result_line_prefixes_row_index() {
        let r = GeoResult {
            lat: "48.2".to_string(),
            lon: "16.37".to_string(),
            display_name: "Wien".to_string(),
            osm_type: Some("relation".to_string()),
            osm_id: Some(78251),
            class: Some("place".to_string()),
            r#type: Some("city".to_string()),
            importance: Some(0.8),
        };
        assert_eq!(
            geo_result_line(&r, Some(3)),
            "3\t48.2\t16.37\trelation\t78251\tplace\tcity\t0.8\tWien\n"
        );
        assert_eq!(
            geo_result_line(&r, None),
            "48.2\t16.37\trelation\t78251\tplace\tcity\t0.8\tWien\n"
        );
    }

    #[test]
    fn column_mapping_builds_structured_query_from_row() {
        let t = Table::parse("street\tcity\tcc\nStephansplatz 1\tWien\tat\n", false).unwrap();
        let m = ColumnMapping {
            street: Some(ColumnRef::parse("street")),
            city: Some(ColumnRef::parse("city")),
            countrycode: Some(ColumnRef::parse("2")),
            ..ColumnMapping::default()
        };
        assert!(!m.is_empty());
        assert_eq!(
            m.query(&t, 0).unwrap(),
            GeoQuery::Structured(StructuredQuery {
                street: Some("Stephansplatz 1".to_string()),
                city: Some("Wien".to_string()),
                countrycode: Some("at".to_string()),
                ..StructuredQuery::default()
            })
        );
    }

    #[test]
    fn column_mapping_empty_cells_become_unset_fields() {
        let t = Table::parse("street\tcity\n\tWien\n", false).unwrap();
        let m = ColumnMapping {
            street: Some(ColumnRef::parse("street")),
            city: Some(ColumnRef::parse("city")),
            ..ColumnMapping::default()
        };
        match m.query(&t, 0).unwrap() {
            GeoQuery::Structured(s) => {
                assert_eq!(s.street, None);
                assert_eq!(s.city.as_deref(), Some("Wien"));
            }
            other => panic!("expected structured query, got {other:?}"),
        }
    }

    #[test]
    fn column_mapping_q_takes_precedence() {
        let t = Table::parse("q\tcity\n Stephansdom \tWien\n", false).unwrap();
        let m = ColumnMapping {
            q: Some(ColumnRef::parse("q")),
            city: Some(ColumnRef::parse("city")),
            ..ColumnMapping::default()
        };
        assert_eq!(
            m.query(&t, 0).unwrap(),
            GeoQuery::FreeForm(" Stephansdom ".to_string())
        );
    }

    #[test]
    fn column_mapping_all_empty_row_yields_empty_structured_query() {
        let t = Table::parse("street\tcity\n\t\n", false).unwrap();
        let m = ColumnMapping {
            street: Some(ColumnRef::parse("street")),
            city: Some(ColumnRef::parse("city")),
            ..ColumnMapping::default()
        };
        match m.query(&t, 0).unwrap() {
            GeoQuery::Structured(s) => assert!(s.is_empty()),
            other => panic!("expected structured query, got {other:?}"),
        }
        assert!(ColumnMapping::default().is_empty());
    }

    #[test]
    fn geo_column_parse_and_name_roundtrip() {
        assert_eq!(GeoColumn::parse("status"), Some(GeoColumn::Status));
        assert_eq!(GeoColumn::parse("osm_type"), Some(GeoColumn::OsmType));
        assert_eq!(GeoColumn::parse("display_name"), Some(GeoColumn::DisplayName));
        assert_eq!(GeoColumn::parse("bogus"), None);
        for c in GeoColumn::all() {
            assert_eq!(GeoColumn::parse(c.name()), Some(*c));
        }
        assert_eq!(GeoColumn::all().len(), 10);
    }

    #[test]
    fn geo_default_columns_are_status_lat_lon() {
        assert_eq!(
            GEO_DEFAULT_COLUMNS,
            &[GeoColumn::Status, GeoColumn::Lat, GeoColumn::Lon]
        );
    }

    fn sample_result() -> GeoResult {
        GeoResult {
            lat: "48.2".to_string(),
            lon: "16.37".to_string(),
            display_name: "Wien, Österreich".to_string(),
            osm_type: Some("relation".to_string()),
            osm_id: Some(78251),
            class: Some("place".to_string()),
            r#type: Some("city".to_string()),
            importance: Some(0.8),
        }
    }

    fn nonempty<T>(v: Vec<T>) -> NonEmpty<T> {
        NonEmpty::new(v).unwrap()
    }

    #[test]
    fn geo_augmented_line_appends_selected_columns() {
        let input = vec!["Stephansplatz 1".to_string(), "Wien".to_string()];
        let columns = nonempty(vec![
            GeoColumn::Status,
            GeoColumn::Lat,
            GeoColumn::DisplayName,
        ]);
        let line = geo_augmented_line(&input, "ok", "", Some(&sample_result()), &columns, false);
        assert_eq!(line, "Stephansplatz 1\tWien\tok\t48.2\tWien, Österreich\n");
    }

    #[test]
    fn geo_augmented_line_error_row_leaves_result_columns_empty() {
        let input = vec!["x".to_string()];
        let columns = nonempty(vec![
            GeoColumn::Status,
            GeoColumn::Error,
            GeoColumn::Lat,
            GeoColumn::Lon,
        ]);
        let line = geo_augmented_line(&input, "error", "HTTP error: 429", None, &columns, false);
        assert_eq!(line, "x\terror\tHTTP error: 429\t\t\n");
        // With the default columns (no `error`), the message is not in-band.
        let defaults = nonempty(GEO_DEFAULT_COLUMNS.to_vec());
        let line = geo_augmented_line(&input, "error", "HTTP error: 429", None, &defaults, false);
        assert_eq!(line, "x\terror\t\t\n");
    }

    #[test]
    fn geo_augmented_line_escapes_when_asked() {
        let input = vec!["a\tb".to_string()];
        let columns = nonempty(vec![GeoColumn::Status, GeoColumn::Lat]);
        let line = geo_augmented_line(&input, "ok", "", Some(&sample_result()), &columns, true);
        assert_eq!(line, "a\\tb\tok\t48.2\n");
    }

    #[test]
    fn column_mapping_unknown_column_is_error() {
        let t = Table::parse("a\n1\n", false).unwrap();
        let m = ColumnMapping {
            city: Some(ColumnRef::parse("nope")),
            ..ColumnMapping::default()
        };
        assert!(m.query(&t, 0).is_err());
    }
}

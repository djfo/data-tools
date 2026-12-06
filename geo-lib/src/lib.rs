//! Geocoding with Nominatim (OpenStreetMap's public geocoding API):
//! query building, result parsing and TSV rendering, plus the mapping
//! from TSV table rows to queries.

use core::{Error, NonEmpty};
use serde::Deserialize;
use tsv_lib::{escape_cell, ColumnRef, Table};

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
pub const GEO_HEADER: &str = "lat\tlon\tosm_type\tosm_id\tclass\ttype\timportance\tdisplay_name";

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
            GeoColumn::DisplayName => result.map(|r| r.display_name.clone()).unwrap_or_default(),
        }
    }
}

/// Columns appended to each input row by default in batch mode.
pub const GEO_DEFAULT_COLUMNS: &[GeoColumn] = &[GeoColumn::Status, GeoColumn::Lat, GeoColumn::Lon];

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
                    Ok(if v.is_empty() {
                        None
                    } else {
                        Some(v.to_string())
                    })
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
    fn geo_column_parse_and_name_roundtrip() {
        assert_eq!(GeoColumn::parse("status"), Some(GeoColumn::Status));
        assert_eq!(GeoColumn::parse("osm_type"), Some(GeoColumn::OsmType));
        assert_eq!(
            GeoColumn::parse("display_name"),
            Some(GeoColumn::DisplayName)
        );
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
    fn column_mapping_unknown_column_is_error() {
        let t = Table::parse("a\n1\n", false).unwrap();
        let m = ColumnMapping {
            city: Some(ColumnRef::parse("nope")),
            ..ColumnMapping::default()
        };
        assert!(m.query(&t, 0).is_err());
    }
}

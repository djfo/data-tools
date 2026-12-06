//! Excel helpers: column references and reading the first worksheet
//! of a workbook as a grid of strings.

use std::path::Path;

use calamine::{open_workbook, Reader};
use core::{Error, NonEmpty};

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
        return Ok(vec![column_index(item).ok_or_else(invalid)?]);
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
        assert_eq!(
            parse_columns("AA:AZ").unwrap().to_vec(),
            (26..=51).collect::<Vec<_>>()
        );
        assert_eq!(parse_columns("A:A").unwrap().to_vec(), vec![0]);
    }

    #[test]
    fn parse_columns_mixes_ranges_and_names() {
        assert_eq!(
            parse_columns("A:D,P,Q,AA:AZ").unwrap().to_vec(),
            [
                vec![0, 1, 2, 3],
                vec![15, 16],
                (26..=51).collect::<Vec<_>>()
            ]
            .concat()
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
}

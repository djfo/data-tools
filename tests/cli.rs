use std::process::Command;

fn fixture() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/sample.xlsx")
}

fn multiline_fixture() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/multiline.xlsx")
}

#[test]
fn converts_first_sheet_to_tsv() {
    let out = Command::new(env!("CARGO_BIN_EXE_xlsx"))
        .arg(fixture())
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "Name\tAge\tCity\nAnna\t34\tWien\nBob\t28\tBerlin\n"
    );
}

#[test]
fn fields_selects_and_reorders_columns() {
    let out = Command::new(env!("CARGO_BIN_EXE_xlsx"))
        .args([fixture(), "-f", "C,A"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "City\tName\nWien\tAnna\nBerlin\tBob\n"
    );
}

#[test]
fn fields_expands_column_range() {
    let out = Command::new(env!("CARGO_BIN_EXE_xlsx"))
        .args([fixture(), "-f", "A:B"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "Name\tAge\nAnna\t34\nBob\t28\n"
    );
}

#[test]
fn fields_accepts_mixed_ranges_and_names() {
    let out = Command::new(env!("CARGO_BIN_EXE_xlsx"))
        .args([fixture(), "-f", "C,A:B"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "City\tName\tAge\nWien\tAnna\t34\nBerlin\tBob\t28\n"
    );
}

#[test]
fn fields_rejects_reversed_range() {
    let out = Command::new(env!("CARGO_BIN_EXE_xlsx"))
        .args([fixture(), "-f", "C:A"])
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn fields_rejects_invalid_column() {
    let out = Command::new(env!("CARGO_BIN_EXE_xlsx"))
        .args([fixture(), "-f", "A,1"])
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn missing_file_fails() {
    let out = Command::new(env!("CARGO_BIN_EXE_xlsx"))
        .arg("does-not-exist.xlsx")
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn escape_flag_keeps_one_record_per_line() {
    let out = Command::new(env!("CARGO_BIN_EXE_xlsx"))
        .args([multiline_fixture(), "-e"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "Text\nline1\\nline2\na\\tb\\\\c\n"
    );
}

#[test]
fn without_escape_specials_pass_through_raw() {
    let out = Command::new(env!("CARGO_BIN_EXE_xlsx"))
        .arg(multiline_fixture())
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "Text\nline1\nline2\na\tb\\c\n"
    );
}

#[test]
fn column_names_with_limit() {
    let out = Command::new(env!("CARGO_BIN_EXE_xls_column_names"))
        .arg("5")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "0\tA\n1\tB\n2\tC\n3\tD\n4\tE\n"
    );
}

#[test]
fn column_names_rejects_invalid_count() {
    let out = Command::new(env!("CARGO_BIN_EXE_xls_column_names"))
        .arg("abc")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn column_names_streams_without_limit() {
    use std::io::{BufRead, BufReader};
    let mut child = Command::new(env!("CARGO_BIN_EXE_xls_column_names"))
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut lines = BufReader::new(stdout).lines();
    assert_eq!(lines.next().unwrap().unwrap(), "0\tA");
    for _ in 1..26 {
        lines.next().unwrap().unwrap();
    }
    assert_eq!(lines.next().unwrap().unwrap(), "26\tAA");
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn no_arguments_shows_usage() {
    let out = Command::new(env!("CARGO_BIN_EXE_xlsx")).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr).unwrap().contains("Usage:"));
}

fn tsv_fixture() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/table.tsv")
}

fn pipes_fixture() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/pipes.tsv")
}

#[test]
fn tsv_to_md_converts_with_alignment_spec() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-to-md"))
        .args([tsv_fixture(), "-a", "llrc"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "| Name | Age | Score |  City  |\n\
         | :--- | :-- | ----: | :----: |\n\
         | Anna | 34  |  91.5 |  Wien  |\n\
         | Bob  | 28  |    77 | Berlin |\n"
    );
}

#[test]
fn tsv_to_md_without_align_uses_default() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-to-md"))
        .arg(tsv_fixture())
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "| Name | Age | Score | City   |\n\
         | ---- | --- | ----- | ------ |\n\
         | Anna | 34  | 91.5  | Wien   |\n\
         | Bob  | 28  | 77    | Berlin |\n"
    );
}

#[test]
fn tsv_to_md_accepts_joined_align_flag() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-to-md"))
        .args(["-allrc", tsv_fixture()])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8(out.stdout)
        .unwrap()
        .starts_with("| Name | Age | Score |"));
}

#[test]
fn tsv_to_md_escapes_pipes_in_cells() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-to-md"))
        .arg(pipes_fixture())
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "| a\\|b | c   |\n| ---- | --- |\n| d\\|e | f   |\n"
    );
}

#[test]
fn tsv_to_md_rejects_invalid_alignment_char() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-to-md"))
        .args([tsv_fixture(), "-a", "lrx"])
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn tsv_to_md_rejects_more_alignments_than_columns() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-to-md"))
        .args([tsv_fixture(), "-a", "lllrc"])
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn tsv_to_md_missing_file_fails() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-to-md"))
        .arg("does-not-exist.tsv")
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn tsv_to_md_no_arguments_shows_usage() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-to-md"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr).unwrap().contains("Usage:"));
}

fn run_xlsx(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_xlsx"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
#[ignore = "TODO: -x shorthand for --header-format excel not yet supported by the clap parser"]
fn x_prepends_excel_column_names() {
    let out = run_xlsx(&[fixture(), "-x"]);
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "A\tB\tC\nName\tAge\tCity\nAnna\t34\tWien\nBob\t28\tBerlin\n"
    );
}

#[test]
#[ignore = "TODO: -x shorthand for --header-format excel not yet supported by the clap parser"]
fn header_format_excel_equals_x() {
    let long = run_xlsx(&[fixture(), "--header-format", "excel"]);
    let short = run_xlsx(&[fixture(), "-x"]);
    assert!(long.status.success() && short.status.success());
    assert_eq!(long.stdout, short.stdout);
}

#[test]
fn header_format_none_matches_default() {
    let none = run_xlsx(&[fixture(), "--header-format", "none"]);
    let default = run_xlsx(&[fixture()]);
    assert!(none.status.success());
    assert_eq!(none.stdout, default.stdout);
}

#[test]
#[ignore = "TODO: -x shorthand for --header-format excel not yet supported by the clap parser"]
fn x_with_fields_names_selected_columns() {
    let out = run_xlsx(&[fixture(), "-x", "-f", "C,A"]);
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "C\tA\nCity\tName\nWien\tAnna\nBerlin\tBob\n"
    );
}

#[test]
#[ignore = "TODO: -x shorthand for --header-format excel not yet supported by the clap parser"]
fn x_with_escape_succeeds() {
    let out = run_xlsx(&[multiline_fixture(), "-x", "-e"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.lines().next(), Some("A"));
    assert!(text.contains("line1\\nline2"));
}

#[test]
fn invalid_header_format_exits_with_2() {
    let out = run_xlsx(&[fixture(), "--header-format", "abc"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("invalid header format"));
}

#[test]
fn missing_header_format_argument_exits_with_2() {
    let out = run_xlsx(&[fixture(), "--header-format"]);
    assert_eq!(out.status.code(), Some(2));
}

const SAMPLE_BODY: &str = "Anna\t34\tWien\nBob\t28\tBerlin\n";

fn stdout_of(args: &[&str]) -> String {
    let out = run_xlsx(args);
    assert!(out.status.success(), "{args:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
#[ignore = "TODO: -<n> shorthand for -d n not yet supported by the clap parser"]
fn drop_removes_leading_rows() {
    assert_eq!(stdout_of(&[fixture(), "-1"]), SAMPLE_BODY);
    assert_eq!(stdout_of(&[fixture(), "-d", "1"]), SAMPLE_BODY);
    assert_eq!(stdout_of(&[fixture(), "--drop", "1"]), SAMPLE_BODY);
    assert_eq!(stdout_of(&[fixture(), "-2"]), "Bob\t28\tBerlin\n");
}

#[test]
#[ignore = "TODO: -<n> shorthand for -d n not yet supported by the clap parser"]
fn drop_zero_is_noop() {
    let default = stdout_of(&[fixture()]);
    assert_eq!(stdout_of(&[fixture(), "-0"]), default);
    assert_eq!(stdout_of(&[fixture(), "-d", "0"]), default);
}

#[test]
fn drop_beyond_row_count_yields_empty_output() {
    assert_eq!(stdout_of(&[fixture(), "-d", "100"]), "");
}

#[test]
#[ignore = "TODO: -<n> shorthand for -d n not yet supported by the clap parser"]
fn drop_last_occurrence_wins() {
    assert_eq!(stdout_of(&[fixture(), "-1", "-2"]), "Bob\t28\tBerlin\n");
    assert_eq!(stdout_of(&[fixture(), "-2", "-d", "1"]), SAMPLE_BODY);
}

#[test]
#[ignore = "TODO: -<n> shorthand for -d n and -x shorthand for --header-format excel not yet supported by the clap parser"]
fn drop_keeps_excel_header_with_pre_drop_width() {
    assert_eq!(
        stdout_of(&[fixture(), "-1", "-x"]),
        format!("A\tB\tC\n{SAMPLE_BODY}")
    );
    assert_eq!(stdout_of(&[fixture(), "-3", "-x"]), "A\tB\tC\n");
}

#[test]
#[ignore = "TODO: -<n> shorthand for -d n not yet supported by the clap parser"]
fn drop_combines_with_fields_and_escape() {
    assert_eq!(
        stdout_of(&[fixture(), "-1", "-f", "C,A"]),
        "Wien\tAnna\nBerlin\tBob\n"
    );
    assert_eq!(stdout_of(&[fixture(), "-1", "-e"]), SAMPLE_BODY);
}

#[test]
fn invalid_drop_exits_with_2() {
    for args in [
        vec![fixture(), "-d", "a"],
        vec![fixture(), "-d", "-1"],
        vec![fixture(), "-d", "1:2"],
        vec![fixture(), "-d"],
        vec![fixture(), "-99999999999999999999999"],
    ] {
        let out = run_xlsx(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
    let out = run_xlsx(&[fixture(), "-d", "a"]);
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("invalid row count"));
}

#[test]
fn tsv_geo_no_arguments_shows_usage() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr).unwrap().contains("Usage:"));
}

#[test]
fn tsv_geo_rejects_free_form_plus_structured() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .args(["Wien", "--city", "Berlin"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("cannot combine"));
}

#[test]
fn tsv_geo_rejects_unknown_option() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .args(["--bogus"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("unknown option"));
}

#[test]
fn tsv_geo_rejects_invalid_limit() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .args(["Wien", "-l", "abc"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn tsv_geo_rejects_missing_option_value() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .args(["--city"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("missing value for --city"));
}

#[test]
fn tsv_geo_help_exits_zero() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8(out.stdout).unwrap().contains("Usage:"));
}

#[test]
fn tsv_geo_input_without_column_selector_fails() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .args(["--input", "addresses.tsv"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("requires at least one column selector"));
}

#[test]
fn tsv_geo_column_selector_without_input_fails() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .args(["--city-col", "city"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("require --input"));
}

#[test]
fn tsv_geo_rejects_input_plus_positional_query() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .args(["--input", "addresses.tsv", "--q-col", "q", "Wien"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("cannot combine --input"));
}

#[test]
fn tsv_geo_input_missing_file_fails_before_any_request() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .args(["--input", "does-not-exist.tsv", "--city-col", "city"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8(out.stderr).unwrap().contains("tsv-geo:"));
}

#[test]
fn tsv_geo_columns_flag_without_input_fails() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .args(["Wien", "-c", "status,lat"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("requires --input"));
}

#[test]
fn tsv_geo_rejects_unknown_output_column() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-geo"))
        .args([
            "--input",
            "addresses.tsv",
            "--q-col",
            "q",
            "-c",
            "status,bogus",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("unknown column"));
}

fn escaped_fixture() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/escaped.tsv")
}

#[test]
fn tsv_select_without_fields_passes_file_through() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-select"))
        .arg(tsv_fixture())
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "Name\tAge\tScore\tCity\nAnna\t34\t91.5\tWien\nBob\t28\t77\tBerlin\n"
    );
}

#[test]
fn tsv_select_fields_by_index_reorders_columns() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-select"))
        .args([tsv_fixture(), "-f", "2,0"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "Score\tName\n91.5\tAnna\n77\tBob\n"
    );
}

#[test]
fn tsv_select_fields_by_name() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-select"))
        .args([tsv_fixture(), "-f", "City,Name"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "City\tName\nWien\tAnna\nBerlin\tBob\n"
    );
}

#[test]
fn tsv_select_accepts_joined_fields_flag() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-select"))
        .args(["-f1", tsv_fixture()])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "Age\n34\n28\n");
}

#[test]
fn tsv_select_escape_decodes_and_reencodes() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-select"))
        .args([escaped_fixture(), "-e"])
        .output()
        .unwrap();
    assert!(out.status.success());
    // Each record stays on one line; escaped fields survive the round trip.
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "name\tnote\nline1\\nline2\ta\\tb\n"
    );
}

#[test]
fn tsv_select_without_escape_passes_escapes_through_raw() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-select"))
        .arg(escaped_fixture())
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "name\tnote\nline1\\nline2\ta\\tb\n"
    );
}

#[test]
fn tsv_select_rejects_out_of_range_index() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-select"))
        .args([tsv_fixture(), "-f", "9"])
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn tsv_select_rejects_unknown_column_name() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-select"))
        .args([tsv_fixture(), "-f", "Nope"])
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn tsv_select_missing_file_fails() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-select"))
        .arg("does-not-exist.tsv")
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn tsv_select_no_arguments_shows_usage() {
    let out = Command::new(env!("CARGO_BIN_EXE_tsv-select"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr).unwrap().contains("Usage:"));
}

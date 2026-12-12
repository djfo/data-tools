# TODO

## Tools

- `tsv-transpose`: transpose a TSV read from stdin to stdout (rows become
  columns), a dependency-free alternative to `datamash transpose`. Decide
  padding for ragged input; proposal: pad short rows with empty fields, since
  `xlsx` emits a rectangular grid anyway.
- `tsv-query`: query TSV tables using simple SQL (DQL) statements
- `tsv-to-md`: convert a TSV file to a Markdown table, with per-column
  alignment via `-a` (e.g. `-a llrc` = left, left, right, center)

## Deferred Work

- `xlsx` shorthands lost in the migration to clap (tests in `tests/cli.rs`
  are `#[ignore]`d until these land):
  - `-<n>` as shorthand for `-d n` (e.g. `-42` drops the first 42 rows).
    clap rejects a lone dash followed by digits as an unknown argument, so
    this likely needs small argv preprocessing before handing over to clap.
  - `-x` as shorthand for `--header-format excel`.
- Make `xlsx` accept all spreadsheet formats calamine supports (`.xlsx`,
  `.xlsb`, `.xls`, `.ods`) instead of only `.xlsx`: switch `read_first_sheet`
  in `src/lib.rs` from `open_workbook` with the pinned `calamine::Xlsx` reader
  to `open_workbook_auto` and match on the returned `Sheets` enum.

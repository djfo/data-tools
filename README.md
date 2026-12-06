# data

Command-line tools for working with Excel documents and TSV tables.

## Binaries

- `xlsx` — convert the first worksheet of an `.xlsx` file to TSV on stdout.
  Supports selecting and reordering columns, including inclusive ranges
  (`-f A,C,E` or `-f A:D,P,Q,AA:AZ`) and escaping special characters so
  each record stays on one line (`-e`). `-x` (`--header-format excel`)
  prepends a header row of Excel column names (`A`, `B`, ..., `AA`).
  `-d N` drops the first N input rows (e.g. to remove header rows); `-N`
  is shorthand (`-2` drops the first two rows).
- `xls_column_names` — print a TSV mapping from zero-based column indices
  to Excel column names (`0 -> A`, `26 -> AA`), optionally limited to N lines.
- `tsv-to-md` — convert a TSV file to a Markdown table on stdout, with
  per-column alignment via `-a` (e.g. `-a llrc` for left, left, right,
  center; `l` = left, `r` = right, `c` = center, `-` = default).
- `tsv-geo` — geocode a place with Nominatim (OpenStreetMap's public
  geocoding API) and print the results as TSV on stdout. Takes either a
  free-form query (`q=`) as a positional argument or a structured query
  via `--street`, `--city`, `--county`, `--state`, `--country`,
  `--postalcode`, `--countrycode`; `-l` limits the number of results.
  Batch mode geocodes one address per row of a TSV file and augments the
  input rows with the results: `tsv-geo --input addresses.tsv
  --street-col street --city-col City --countrycode-col 6` (column
  selectors are zero-based indexes or header names). By default each row
  gets `status` (`ok`/`error`/`skipped`), `lat` and `lon` appended;
  `-c status,lat,lon,display_name,...` selects other columns. Requests
  are spaced to respect Nominatim's rate limit.
- `tsv-select` — print a TSV file to stdout line by line, optionally
  keeping only selected columns via `-f` (zero-based indexes or header
  names, e.g. `-f 2,0` or `-f City,Name`); `-e` decodes escaped input
  (as produced by `xlsx -e`) and re-escapes the output.

## Usage

```sh
cargo run --bin xlsx -- file.xlsx -f A:D,P,Q,AA:AZ -1 -e -x
cargo run --bin xls_column_names -- 30
cargo run --bin tsv-to-md -- table.tsv -a llrc
cargo run --bin tsv-geo -- "Stephansdom, Wien" -l 3
cargo run --bin tsv-geo -- --street "Stephansplatz 1" --city Wien --countrycode at
cargo run --bin tsv-geo -- --input addresses.tsv --city-col City --countrycode-col cc -l 1
cargo run --bin tsv-select -- table.tsv -f City,0
```

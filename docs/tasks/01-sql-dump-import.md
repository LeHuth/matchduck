# Task 1: Import T-SQL dump files

Read [README.md](README.md) first.

## Goal

A `.sql` file exported from a customer's MSSQL database imports as a table,
through the same dialog, plan, and report as CSV files and workbooks. Today
every file that isn't `.xlsx` is read as CSV, so these files fail.

## The format

The real files are in `/workspace/sharc_dev_data/VS_DATA/dbo_*.sql`. They look
like a Beekeeper export:

```sql
CREATE TABLE [dbo].Theater (
  TheaterID int IDENTITY(1,1) NOT NULL,
  Theater varchar(50)  NOT NULL,
  Liefersperre bit  NOT NULL,
  EDINr int  NULL,
  Betreiberwechseldatum datetime  NULL,
  Garantie numeric  NOT NULL,
  TheaterChangeUID timestamp  NOT NULL,
)

ALTER TABLE [dbo].Theater ADD CONSTRAINT PK__Theater__TheaterID PRIMARY KEY (TheaterID);insert into [dbo].[Theater] ([TheaterID], [Theater], …) values (44, 'Mike''s Kino', …, '2013-08-12T00:00:00.000Z', 0, X'00000000004fdce5', 815);
insert into [dbo].[Theater] (…) values (…);
```

What the real files contain, and the parser must handle:

- A trailing comma after the last column of `CREATE TABLE`.
- The first `insert` on the same line as the `ALTER TABLE` before it.
- Strings with `''` for a quote, and strings that span lines (1,544 lines of
  the Theater file are continuation lines; some hold `\r\n`).
- `NULL`, integers, `X'…'` hex literals for `timestamp` columns, and dates as
  `'2013-08-12T00:00:00.000Z'`.
- Names as `[dbo].Theater`, `[dbo].[Theater]`, and bare.

So split statements with a tokenizer that knows strings, not by line or by
`;`.

## What to build

In `crates/matchduck-core`: a new module `sql_dump.rs` for parsing, wired into
`file_import.rs`.

1. **Format.** `file_import::format` returns a new `Format::SqlDump` for the
   extension `.sql`.
1. **Tokenizer and parser** (`sql_dump.rs`, no DuckDB in it):
   - Tokens: identifiers (bare, `[…]`, `"…"`), string literals (`'…'` with
     `''`, optional `N` prefix), hex literals (`X'…'` and `0x…`), numbers
     (sign, decimals), `NULL`, punctuation. Skip `--` and `/* */` comments.
   - Statements: `CREATE TABLE name (columns)` gives the table's original
     name, and per column its name and type with precision. Ignore
     `IDENTITY`, `NULL`, `NOT NULL`, `DEFAULT`, and constraints.
     `INSERT INTO name [(columns)] VALUES (…)[, (…)]` gives rows. Skip every
     other statement (`ALTER TABLE`, `SET`, `GO`, `USE`).
   - A value that is neither a literal nor `NULL`, such as a function call,
     fails the file with the line number.
   - An `INSERT` for a table without a `CREATE TABLE` in the same file fails
     the file: "… has rows for X but no CREATE TABLE for it; export the table
     with its structure".
   - An `INSERT` with a column list fills the listed columns, in any order;
     the others are `NULL`.
1. **Types.** Map the T-SQL type to DuckDB; anything unknown becomes
   `VARCHAR`.

   | T-SQL | DuckDB |
   | --- | --- |
   | `int` | `INTEGER` |
   | `bigint`, `smallint`, `tinyint` | `BIGINT`, `SMALLINT`, `SMALLINT` |
   | `bit` | `BOOLEAN` |
   | `varchar`, `nvarchar`, `char`, `nchar`, `text`, `ntext`, `uniqueidentifier` | `VARCHAR` |
   | `datetime`, `datetime2`, `smalldatetime` | `TIMESTAMP` |
   | `date` | `DATE` |
   | `numeric`, `decimal` (default `(18,0)`), `money` | `DECIMAL(p,s)`, `DECIMAL(19,4)` |
   | `float`, `real` | `DOUBLE` |
   | `timestamp`, `rowversion`, `binary`, `varbinary`, `image` | `BLOB` |

   T-SQL `timestamp` is a row version, not a time. A date literal ending in
   `Z` is stored as written, without a time-zone shift.
1. **Load.** Create the table with the mapped types and no constraints
   (`relations.rs` manages all keys), then insert the parsed values with a
   prepared statement or `duckdb::Appender`, in one transaction per table. A
   failing file leaves an existing table of the same name alone, as the
   workbook import does: load into a temporary name and swap, or check how
   `create_table_keeping_text` handles it. Don't call
   `narrow_integer_columns`; the types are explicit.
1. **Encoding.** Honour a UTF-8 or UTF-16 LE byte-order mark. Otherwise read
   as UTF-8, and when that fails as Windows-1252, and report it in the
   outcome's `encoding` like the CSV import does (`Latin-1`).
1. **Naming.** A file with one table is named like a CSV file:
   `table_name(path, None, prefix)`, so prefix `tobis` and
   `dbo_Theater_2026-12-07_123050.sql` give
   `tobis_dbo_Theater_2026_12_07_123050`. A file with several `CREATE TABLE`
   statements gives one table each, named like workbook sheets
   (`prefix_file_table`). `sources()` needs the table names for the plan:
   parse the file there too. The files are a few megabytes, so reading them
   twice is fine.
1. **Plan and outcome.** `PlannedTable` and `ImportOutcome` have a `sheet`
   field. For a dump with several tables, the table's original name goes
   there. Either keep the field name and adjust the two doc comments, or
   rename it to something neutral in Rust, `src/types.ts`,
   `ImportDialog.vue`, and `ImportReport.vue`; pick the smaller change.
1. **Frontend.** In `src/pickFiles.ts`, add `sql` to the file filter and to the
   prompt text. In `App.vue`, the drop overlay says "CSV or Excel files";
   include SQL dumps. Check `ImportReport.vue` for wording that assumes CSV.

## Tests

In `sql_dump.rs`, on inline text:

- The sample above, including the same-line `ALTER`/`insert`, gives the
  columns with mapped types and the rows.
- A string with `''`, a string that spans lines, a string that holds `;` and
  `)`, and `N'…'`.
- `NULL`, negative and decimal numbers, `X'…'`, and a date literal.
- A multi-row `VALUES`, an `INSERT` with a reordered column list, and one
  without a column list.
- A function call as a value fails with the line number.
- Rows without `CREATE TABLE` fail with the message above.

In `file_import.rs`, with a scratch file (see `scratch_dir`):

- A `.sql` file imports with the expected table name, row count, and DuckDB
  column types (`duckdb_columns()`).
- Importing it again replaces the table; a broken file reports `Failed` and
  leaves the earlier table.
- A Windows-1252 file imports and reports `Latin-1`.

## Check on the real data

Import the three files with prefix `tobis` through the dev server. Expect
2,217, 5,734, and 1,510 rows, `FFANr` as `INTEGER`, and
`SELECT count(*) FROM tobis_dbo_Theater_2026_12_07_123050 WHERE FFANr <> 0`
to give 1,267. Check that a multi-line `Notiz` and a name with an apostrophe
(`Mike's Kino`, TheaterID 44) arrive intact. Then add the relations the
Relations view suggests and import again, to confirm the keys go back on.

## Out of scope

Dumps of other databases (MySQL backticks, PostgreSQL `COPY`), `INSERT …
SELECT`, and data-only files without `CREATE TABLE`.

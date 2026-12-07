# Task 5: Export

Read [README.md](README.md) first. Task 4 is done before you start: read
`fill.rs`, above all `matchduck_fill_result`.

## Goal

Write the files a person runs against the customer's MSSQL database: a script
that sets the missing FFA numbers, a script that undoes it, and a report of
every theater.

The one rule that can't break: **no statement changes a row whose `FFANr`
isn't `0`.** The customer database may have changed since the dump, so the
guard is in every `UPDATE`, not only in the choice of rows.

## What to build

A new module `export.rs` in `crates/matchduck-core`.

### The fill script

`<customer>_ffa_fill_<yyyy-mm-dd>.sql`, UTF-8 with a byte-order mark, CRLF
line ends, so SQL Server Management Studio shows the umlauts in the comments:

```sql
-- matchduck: FFA numbers for TOBIS, written 2026-12-07 16:40 UTC
-- Theater table of the dump: tobis_dbo_Theater_2026_12_07_123050 (2,217 theaters)
-- Sets FFANr on 114 theaters that have none: 109 matched automatically, 5 accepted in the review.
-- Not changed: 1,267 theaters that have a number, 12 that differ from the reference (listed at the end),
-- 20 open in the review, 5 rejected, 799 without a match.
-- No statement changes a row whose FFANr is not 0.
SET XACT_ABORT ON;
SET NOCOUNT ON;
BEGIN TRANSACTION;
DECLARE @filled int, @skipped int;
SET @filled = 0;
SET @skipped = 0;

-- 58 Kinocenter Gernsbach, Bleichstr.40, 76593 Gernsbach  <-  SHARC 162: Kinocenter Gernsbach, Bleichstraße 40, Gernsbach (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2098
 WHERE [TheaterID] = 58 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2098);
IF @@ROWCOUNT = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

…

SELECT @filled AS filled, @skipped AS skipped, 114 AS expected;
COMMIT TRANSACTION;

-- Differences between this database and the reference. Nothing was changed.
-- 730 Linden-Theater has 15130; SHARC has 1513 for Linden-Theater / Frechen-Film e. V., Lindenstraße 16, Frechen
```

- One `UPDATE` per row of `matchduck_fill_result`, ordered by theater ID.
- The `NOT EXISTS` guard keeps the script from creating a duplicate number.
  Leave it out only for a row with origin `manual` whose `number_in_use` is
  true: a person accepted that duplicate knowingly. Say so in that row's
  comment.
- `@@ROWCOUNT` is read in the statement right after its `UPDATE`.
- No `GO`, so the transaction and the variables span the whole script.
- Declare and set variables in separate statements, and don't use `+=`, so the
  script runs on old SQL Server versions.
- The theater ID and the number are written as integer literals from integer
  values, never from text. Comments are single-line `--`; replace line breaks
  in names with a space.
- Table, key, and number column default to `[dbo].[Theater]`, `TheaterID`,
  and `FFANr`, and can be overridden. Bracket-quote them, doubling `]`.
- With nothing to fill, write the script anyway, with the header, the
  differences, and no `UPDATE`.

### The undo script

`<customer>_ffa_fill_<date>_undo.sql`, same framing. Per filled theater:

```sql
UPDATE [dbo].[Theater] SET [FFANr] = 0 WHERE [TheaterID] = 58 AND [FFANr] = 2098;
```

It resets only a row that still holds the number the fill script wrote.

### The report

`<customer>_ffa_fill_<date>_report.csv`: `;` as the delimiter, UTF-8 with a
byte-order mark, so Excel opens it directly. Write it from Rust; DuckDB's
`COPY` writes no byte-order mark. One row per theater of the customer:

`theater_id`, `name`, `street`, `postal_code`, `city`, `ffa_before`,
`ffa_after`, `result`, `reason`, `reference_source`, `reference_id`,
`reference_name`, `reference_street`, `reference_city`, `score`.

`result` is one of `kept`, `filled_auto`, `filled_manual`, `differs`,
`review_open`, `rejected`, `no_match`. Quote fields that hold `;`, `"`, or a
line break.

### Commands

| Command | Args | Result |
| --- | --- | --- |
| `previewFillScript` | `{ customer, target? }` | `{ script: string }` |
| `exportFill` | `{ customer, directory, target? }` | `ExportResult` |

```ts
interface ExportTarget { table: string; idColumn: string; ffaColumn: string }  // defaults: dbo.Theater, TheaterID, FFANr
interface ExportResult {
  script: string; undoScript: string; report: string;   // the paths written
  filled: number; differs: number; reviewOpen: number; rejected: number; noMatch: number;
}
```

- `target.table` is given as `schema.table` or `table`; split it at the first
  dot.
- `exportFill` fails when the customer has no run, or the directory doesn't
  exist. It replaces files of the same name.
- `previewFillScript` returns the same text that `exportFill` writes, from one
  function.
- A customer name becomes a file name through `file_import::sanitize_name`.

## Tests

In-memory database with a few rows in the task 4 tables (build them through
`fill::run`, not by hand, so the two modules stay in step):

- The full script text for a small case, compared as a string: header counts,
  one automatic fill, one manual fill of a number in use (no `NOT EXISTS`),
  the differences section.
- A theater with a number never appears in an `UPDATE`, even when a decision
  for it is forced into `fill.json` by hand.
- Every `UPDATE` in the fill script contains `[FFANr] = 0`: assert it over all
  statements of a larger generated case.
- A name with a line break, a quote, and `--` stays inside its comment line.
- The script file starts with the byte-order mark and uses CRLF.
- A table name with a schema, without one, and with a `]`.
- The undo script has one statement per fill, each with the written number in
  its `WHERE`.
- The report has one row per theater and quotes a name that holds `;`.
- No fills: the script has no `UPDATE` and still lists the differences.

## Check on the real data

Export the `TOBIS` run to a scratch folder. Put in your report: the header of
the script, and the result of these checks, done with `grep` or a few lines of
script, not by eye:

- The number of `UPDATE` statements equals `toFill`.
- No theater ID in an `UPDATE` belongs to a theater whose `FFANr` in the dump
  isn't `0`.
- No number is written to two theaters.
- The report has 2,217 data rows.

There is no SQL Server in the devcontainer, so the script can't be run here.
Say that in the report; the person who started you runs it against a test
database.

## Out of scope

The UI (task 7), other SQL dialects, and writing to a database directly.

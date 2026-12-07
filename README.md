# matchduck

matchduck is a desktop app for querying CSV and Excel files with SQL. It runs
[DuckDB](https://duckdb.org) inside the app, so there's no database server to
set up.

The app is built with Tauri 2 and Vue 3, like boxoffice-viewer, mail-viewer,
and aim. Rust runs every query, and Vue only shows what Rust returns.

## Features

- **Query** (the start page): match two tables and build one combined table
  step by step. Choose table A and B and the field each one matches on, such
  as `FFANr` and `Kino FFA ID`, and click **Write SQL and run**. matchduck
  writes the SQL into the editor, runs it, and shows the result. You can change
  the SQL or write your own; Ctrl+Enter runs it. **Save as table** stores the
  result with every row, so you can match it against the next source.
  - Keys are compared as trimmed text, so `123`, ` 123 `, and a text `123`
    match. **Treat 0 as no value** (on by default) keeps rows whose key is `0`
    from matching each other.
  - Rows of one table that share a key, such as one row per screen, collapse
    into the first imported one; `<source>_rows` counts them. Rows without a
    key stay as they are.
  - **All from both** keeps every row of both tables, **All from A** every row
    of A, and **Only matches** the rows found in both. `found_in` says where a
    row came from: `both`, or the source prefix of A or B.
  - Columns that both tables have get the source prefix in front, such as
    `VSTobis_Strasse` and `sharc_Strasse`.
  - The window shows the first 1,000 rows of a result.
- **Matching matrix**: which theater ID of each customer belongs to which SHARC
  Kino ID. After matching a SHARC table and a customer's table on the FFA
  number, **Add to matrix** (under the result) asks for the SHARC Kino ID
  column, the customer's theater ID column, and the customer's name, which
  default to columns named like `Kino ID` and `TheaterID` and the customer
  table's source prefix. The **Matrix** page lists the customers, the ambiguous
  candidates, and the matrix.
  - The pairs come from the raw rows of both tables, not from the collapsed
    match result, so a second theater with the same FFA number isn't hidden. A
    SHARC cinema with several screens is still one pair.
  - Only clear 1:1 pairs go into the matrix. A SHARC cinema that matches
    several theaters of the customer, or a theater that matches several SHARC
    cinemas, is left out and listed with the reason, to resolve in the data.
  - Adding a customer again replaces its pairs, so importing a new export and
    adding it again refreshes the customer.
  - In SQL and Beekeeper: the view `matching_matrix` has one row per SHARC Kino
    ID and one column per customer; `matchduck_matches` holds the pairs and
    `matchduck_unresolved` the ambiguous candidates. IDs are stored as text.
- **Import CSV and Excel files**: click **+** next to **Tables**, or drop files
  on the window. A dialog asks for a **source prefix**, the database the files
  come from, and shows the table names it gives. Each CSV file becomes a table
  named after the prefix and the file, reduced to letters, digits, and underscores:
  prefix `sharc` and `dbo_Ort_2026-12-07.csv` give `sharc_dbo_Ort_2026_12_07`.
  The suggested prefix is the folder that holds the files, else the prefix of
  the last import; an empty prefix leaves the file name alone. Tables from
  different databases with different prefixes don't replace each other.
  Importing a file again with the same prefix replaces its table; the dialog
  marks the tables that would be replaced.
- **Excel workbooks** (`.xlsx`): each sheet becomes a table named
  `prefix_file_sheet`; a workbook with one sheet is named like a CSV file. A
  sheet's table must start in cell A1 with a header row: a sheet with a title or
  empty rows above its table imports no rows, so matchduck reports it as failed
  and leaves an existing table alone. Empty sheets are skipped. DuckDB guesses a
  column's type from its first rows; when a later cell doesn't fit, such as `-`
  in a number column, that column is kept as text, with every value, and the
  import report names it. A date column whose first cells hold dates without a
  time loses the time of later cells; that's DuckDB's guess, not matchduck's. The old `.xls` format isn't supported; save
  such files as `.xlsx`. DuckDB reads workbooks with its `excel` extension, which
  it downloads from duckdb.org on first use. DuckDB detects the delimiter, the
  header, and the column types. Number columns that hold only whole numbers
  become `INTEGER` when every value fits, and stay `BIGINT` or `DOUBLE`
  otherwise: Beekeeper's DuckDB driver follows foreign keys past the first level
  only for `INTEGER` columns, and Excel stores every number as `DOUBLE`.
- **Encoding**: files are read as UTF-8. When DuckDB rejects a file as invalid
  UTF-8, it's read again as Latin-1, and the import report says so. Windows-1252
  matches Latin-1 except for a few characters such as `€`, `„`, and `“`.
- **Import report**: the imported tables with their row counts, and for each
  file that failed, DuckDB's error. One broken file doesn't stop the others.
- **Tables**: the sidebar lists the tables with their row counts. Click one to
  see its columns and types, and the relations that start there. **Delete
  table** drops the table from the database; the CSV file stays on disk, and the
  table's relations come back when you import it again.
- **Relations**: matchduck suggests relations from column names, such as
  `Theater.AdresseID → Adresse.AdresseID`, and you add them or define your own.
  Each relation becomes a foreign key in the database, so Beekeeper can follow
  it. For more information, see [Relations](#relations).
- **Database sharing**: on the start view, under **Database**. For more
  information, see [Use the database in other tools](#use-the-database-in-other-tools).

## Project layout

| Path | Contents |
| --- | --- |
| `crates/matchduck-core` | The DuckDB connection, the command dispatcher `Session::handle`, and the MCP tools in `mcp.rs`. `database.rs` decides when the database file is open, `relations.rs` checks relations and writes the keys, `file_import.rs` imports CSV files and workbooks, `matching.rs` writes the SQL that matches two tables, `matrix.rs` keeps the matching matrix, `tables.rs` lists the tables, and `result_json.rs` turns DuckDB values into JSON. |
| `crates/mcp-http` | The MCP endpoint over HTTP on 127.0.0.1, for the dev server and the Tauri app. |
| `crates/dev-server` | A small HTTP server that exposes the same commands, so the UI also runs in a browser. It also serves `/mcp`. |
| `src-tauri` | The Tauri shell. One `call` command forwards to `Session::handle`. |
| `src` | The Vue frontend. `src/api.ts` sends every command through Tauri IPC or the dev server. |

## Prerequisites

- Rust (stable).
- Node.js 22 or later.
- A C++ compiler. The `duckdb` crate builds DuckDB from source, which takes
  several minutes the first time.
- The Tauri 2 system dependencies for your platform. For more information, see
  [Tauri prerequisites](https://tauri.app/start/prerequisites/).

## Run the desktop app

1. Install the frontend dependencies:

   ```
   npm install
   ```

1. Start the app in development mode:

   ```
   npm run tauri dev
   ```

To build an installer, run `npm run tauri build`.

## Run the UI in a browser

1. Start the dev server:

   ```
   npm run dev-server
   ```

1. In a second terminal, start Vite:

   ```
   npm run dev
   ```

1. Open `http://localhost:1450`.

In browser mode, the import asks for a path that the dev server can read.

To run the desktop app and the dev server at the same time, give the dev server
its own data folder: `npm run dev-server -- --data DEV_DATA_FOLDER`. Otherwise
the two compete for the lock on one database file.

## Connect Claude Code

The app serves an MCP endpoint at `http://127.0.0.1:8817/mcp`, in the desktop
app and the dev server alike. Claude Code gets one tool, `query`, which runs one
SQL statement in the app's DuckDB and returns at most 1,000 rows.

1. In the app, under **Claude Code**, click **Copy**.
1. Run the copied command once in a terminal. It looks like this:

   ```
   claude mcp add --transport http matchduck http://127.0.0.1:8817/mcp --header "Authorization: Bearer TOKEN"
   ```

- The endpoint only answers requests that carry the token and come from no
  foreign web page. The token is in `mcp-token` in the app data folder
  (`~/.local/share/dev.matchduck.app/`). To lock out an old configuration,
  delete that file and restart the app.
- The desktop app uses port 8817, or `MATCHDUCK_MCP_PORT`. When the dev server
  already uses that port, the desktop app runs without the endpoint.
- DuckDB reads any file that the app can read, for example
  `SELECT * FROM '/path/data.csv'`. Through the `query` tool, Claude Code can
  read those files too.
- The `query` tool can also change data: whatever Claude Code creates, changes,
  or drops is saved in your database.

## Storage

The app data folder (`~/.local/share/dev.matchduck.app/`) holds the database
`matchduck.duckdb`, `settings.json`, `relations.json`, and the MCP token. Imported tables stay in
the database until you import the file again or drop the table with SQL.

## Relations

The **Relations** view lists suggestions, your relations, and a form to add one.
A relation is suggested where a column is named after another table plus `ID`,
and that table has a column of the same name. A table also matches when one of
the `_`-separated parts of its name does, so `Theater.AdresseID` is suggested
for `dbo_Adresse_2026_12_07` too. When a matching table comes from the same
source, that is, shares the first `_` part of its name, matches from other sources
aren't suggested: `sharc_Theater.AdresseID` suggests `sharc_Adresse`, not
`dcwms_Adresse`. A column named after its own table, such as
`sharc_Adresse.AdresseID`, is never suggested. Dismissed suggestions don't come
back.

matchduck writes each relation into the database as a foreign key, and puts a
primary key on the column it points to (a unique key, when a table is pointed to
on more than one column). A relation stays without a key, and the view says why,
when:

- a row has a value with no match in the other table (an orphan row),
- the column it points to has empty or repeated values,
- the two columns have different types, such as `INTEGER` and `BIGINT`, or
- relations point at each other in a circle.

No row is changed to make a key fit. Fix the data and import it again, and the
key follows.

DuckDB can't add a foreign key to an existing table, and can't replace a table
that a key points to. So matchduck rebuilds the tables involved, in one
transaction, whenever the keys change, and around every import. It manages all
primary, unique, and foreign keys of the database this way: keys that you create
with SQL are removed with the next change. Column types, `NOT NULL`, and
defaults survive a rebuild; `CHECK` constraints don't.

The relations are stored in `relations.json` in the app data folder, so they
survive deleting the database file.

## Use the database in other tools

DuckDB locks its database file. Any number of processes can open it read-only
at the same time, but a process that writes needs the file to itself.

- **Shared** (the default): matchduck opens the file only while a command runs:
  read-only to list tables and run queries, and read-write to import or to run
  a statement that changes data. Connect other tools, such as Beekeeper,
  read-only. matchduck then keeps working next to them, except that imports fail
  until they disconnect.
- **Kept open**: clear **Let other tools open the database file**. matchduck
  keeps the file open and locked until it quits.

matchduck creates the database file in the storage format of DuckDB 1.4
(`storage_compatibility_version` `v1.4.0`), the newest format that Beekeeper's
bundled DuckDB reads. A file created by a matchduck version before this setting
uses DuckDB 2.0's format, which Beekeeper can't read. To convert it, quit
matchduck, delete `matchduck.duckdb` and `matchduck.duckdb.wal`, and import your
files again.

`read_csv` treats a path as a glob pattern, so file names with `*`, `?`, or `[`
can match other files or fail to import.

## Test

```
cargo test --workspace
```

To check the frontend types, run `npx vue-tsc --noEmit`.

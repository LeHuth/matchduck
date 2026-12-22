# matchduck

matchduck is a desktop app for querying CSV files, Excel workbooks, and SQL
dumps with SQL, and for filling in the missing FFA numbers of a customer's
theaters. It runs [DuckDB](https://duckdb.org) inside the app, so there's no
database server to set up.

The app is built with Tauri 2 and Vue 3, like boxoffice-viewer, mail-viewer,
and aim. Rust runs every query, and Vue only shows what Rust returns.

## Team sync

The desktop Fill page can share decisions across customers linked by the
[Matchduck directory](crates/sync-server/README.md#run-a-team-session).
The host dashboard shows connected colleagues, imported decisions and new
changes. Team sync is optional and off until you pair the app.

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
- **Reference**: the FFA numbers that matchduck fills in from. Import the SHARC
  export and the master data, such as the TOBIS `Theater`, `Adresse`, and `Ort`
  dumps, then click **Add source** and pick each table. matchduck suggests the
  columns, or the `Adresse` and `Ort` tables of a VS dump. **Add another table**
  joins sheets such as SHARC's cinema and hall sheets into one source.
  - The page shows how many numbers the sources confirm, hold alone, or
    dispute, and lists every difference by kind. A number is disputed when the
    sources give it to different cinemas, one source uses it twice, or one
    cinema has different numbers.
  - No number means `0`, `NULL`, an empty text, or `-`, as SHARC writes it, in
    the reference and at the customer alike.
  - To settle a difference between two cinemas, say which source is right, or
    that both are. The wrong source's row then leaves the reference, and the
    number is no longer disputed. Claude can suggest these verdicts; see
    [Let Claude assess the reference](#let-claude-assess-the-reference).
  - After importing a newer export, reload the source, or click **Reload all**.
  - In SQL and Beekeeper: the view `ffa_reference` has one row per number.
- **Fill**: compares a customer's theaters with the reference and puts each in
  one of five states: has a number, differs from the reference, filled
  automatically, in review, or no match. Click **Add customer**, pick the
  customer's theater table, and click **Run**. With a customer there, **Add
  customer** is under **More actions** (the **…** button) on the customer
  card.
  - matchduck never changes a number that a theater already has. Where that
    number disagrees with the reference, the theater is listed under **Differ**,
    for someone to check in the customer's database. The view
    `matchduck_fill_conflicts` lists these conflicts for SQL and Beekeeper.
  - Two records are the same cinema when their name and address agree. Another
    cinema at the same address, or the same name at another address, is a
    candidate for the review, never an automatic fill.
  - Only a unique, confident match whose number is undisputed and unused at the
    customer is filled automatically. A number that isn't 4 or 7 digits long,
    and a 7-digit number, which belongs to an open-air or drive-in venue, for a
    theater whose name doesn't say open air, wait for you too. Everything else
    waits in **Review**:
    accept a candidate, type the number, or click **No number**. On
    **Automatic**, **Reject** takes a fill back; on **No match**, you can type a
    number. **Undo** removes a decision.
  - In **Focus mode**, press **→** or click **Skip** to leave a theater open.
    Choose **Review skipped** on the Review tab or at the end of a pass to
    revisit only skipped theaters that still need a decision. Matchduck keeps
    skips locally for each customer and matching run. Team files don't carry
    them. For items skipped before this feature, use **Focus mode** to review
    all open theaters.
  - **Details** on a theater shows what you need for a hard case: every column
    of the theater's row and of each candidate's source rows, such as operator
    changes, notes, and closed flags, who else in the reference has each
    candidate's number and why it is disputed, near misses, and the customer's
    other theaters with that number or at the same address. **Rows** on a
    holder of a number or a near miss opens its rows in every table of its
    source, such as SHARC's cinema and hall sheets; holders that aren't
    candidates start open.
  - **What stands out** on top of the details lists, one sentence each:
    hall numbers in SHARC's hall sheet that do or don't start with the
    cinema's number, a reference row with the theater's `EDINr`, a candidate's
    number that a source gives to a cinema in another town, and closed flags,
    operator-change dates, and notes that mention a closure, a new operator, a
    rename, or a merger.
  - Decisions are saved as you make them, in `fill.json`, and survive a new
    dump. Click **Run again** after importing a new dump or changing the
    reference. When the reference changed after a run, the customer card and
    the Export card say so.
  - Each run also tests the matcher on the theaters that already have a number
    and reports how many it would have set to another number than they have.
    This also works for a customer whose dump is a reference source: its own
    rows are no evidence, and they don't make a number count as disputed in
    this test.
- **Export** (on the **Fill** page): writes five files into a folder that you
  choose: a T-SQL script that sets the missing numbers, an undo script, a
  report of every theater, the conflicts with the reference (both `.csv`,
  `;`-separated, for Excel), and the decisions file
  `<customer>_ffa_fill_<date>_decisions.json` (see **Team files**).
  - Every `UPDATE` of the script changes a row only while its `FFANr` is still
    `0` or `NULL`, and doesn't write a number that another theater already
    has, so the script never overwrites a number, even if the customer's
    database changed after the dump. When you accept a number although
    another theater has it, the script allows that one duplicate and still
    stops any further one.
  - The undo script resets only the rows that still hold the number that the
    script wrote.
  - **Preview script** shows the script first. Under **Target table**, you can
    change the table and the two columns, `dbo.Theater`, `TheaterID`, and
    `FFANr` by default.
- **Team files**: a coordinator hands customers to several ops users and gets
  their work back as files. **Open a file** on the start page opens each of
  them, and so does dropping one on the window. A dialog first shows what the
  file brings and changes nothing until you confirm; afterwards a report lists
  the warnings and the entries that weren't added, until you dismiss it.
  - **Reference file** (`matchduck_reference_<date>.matchduck`): the tables of
    the reference sources, their definitions, and the settled differences.
    **Save reference file** on the **Reference** page rebuilds the reference
    from the tables as they are and writes it. Opening it replaces the
    reference, after a backup of the old one, and rebuilds it from those
    tables, so everyone fills against the same numbers. A rebuilt
    reference that differs from the coordinator's is a warning.
  - **Customer package** (`<customer>_package_<date>.matchduck`): one
    customer's tables, its fill definition, and the decisions made so far,
    such as Claude's. **Share** > **Create package** on the customer card
    writes it, from
    a run that is up to date. Opening it needs the reference, runs the fill,
    keeps the decisions already there and adds the package's where there are
    none, and warns where the run differs from the coordinator's.
  - **Decisions file** (`<customer>_ffa_fill_<date>_decisions.json`): every
    export writes it. It holds the customer's decisions and assessments, each
    with its time and the theater it was made about, and every number the
    script sets. **Share** > **Save decisions** on the customer card writes
    the same file
    on its own, as `<customer>_decisions_<date>.json`. Opening it backs up
    the decisions there and brings the file's back: **Load, the file wins**
    or **Load, keep mine** where they differ from the ones there, or **Load**
    where none does. It skips entries
    whose theater changed or that would now be refused, and reports where the
    reference, the run, or the script's numbers differ from the file.
  - An ops user sends the whole export folder back. For the steps, see
    [Work as a team](docs/guide.md#work-as-a-team) in the guide.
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
  - A SHARC cinema that matches several theaters of the customer, such as an
    old and a new record of one cinema, pairs with all of them: its cell lists
    the IDs, `38, 4657`. The **Matrix** page counts and lists these cinemas.
  - A theater that matches several SHARC cinemas is left out and listed with
    the reason, to resolve in the data.
  - Adding a customer again replaces its pairs, so importing a new export and
    adding it again refreshes the customer.
  - A customer whose dump still lacks numbers goes in from its fill: **Share**
    > **Add to matrix** on the customer card of the **Fill** page asks for
    the SHARC
    table, its FFA number column, and its Kino ID column. Each theater pairs
    by the number it has, or else by the one the fill sets, including numbers
    the assistant accepted that nobody confirmed yet. The matrix keeps the
    pairs as they were then; after more decisions or a new run, add the
    customer again. The customer goes in under its name on the Fill page, so
    remove an entry added under another name from the Query page.
  - In SQL and Beekeeper: the view `matching_matrix` has one row per SHARC Kino
    ID and one column per customer; `matchduck_matches` holds the pairs and
    `matchduck_unresolved` the ambiguous candidates. IDs are stored as text.
- **Import CSV files, Excel workbooks, and SQL dumps**: click **+** next to
  **Tables**, or drop files on the window. A dialog asks for a **source prefix**, the database the files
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
- **SQL dumps** (`.sql`): matchduck imports a T-SQL dump, `CREATE TABLE` plus
  `INSERT` statements as Beekeeper exports them, as a table with the column
  types of the dump. Other statements are skipped. A dump with one table is
  named like a CSV file; a dump with several gives one table each, named
  `prefix_file_table`.
- **Encoding**: files are read as UTF-8. When DuckDB rejects a file as invalid
  UTF-8, it's read again as Latin-1, and the import report says so. Windows-1252
  matches Latin-1 except for a few characters such as `€`, `„`, and `“`. A SQL
  dump with a UTF-16 byte-order mark is read as UTF-16.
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
| `crates/matchduck-core` | The DuckDB connection, the command dispatcher `Session::handle`, and the MCP tools in `mcp.rs`. `database.rs` decides when the database file is open, `relations.rs` checks relations and writes the keys, `file_import.rs` imports CSV files, workbooks, and SQL dumps, `sql_dump.rs` reads T-SQL dumps, `matching.rs` writes the SQL that matches two tables, `matrix.rs` keeps the matching matrix, `tables.rs` lists the tables, and `result_json.rs` turns DuckDB values into JSON. `theater_source.rs` reads a list of cinemas from a flat table or a VS dump, `reference.rs` builds the FFA reference, `fill.rs` runs the fill-in and keeps the decisions, and `export.rs` writes the fill script, the undo script, and the report. |
| `crates/address-match` | Decides whether two records are the same cinema by name, street, postal code, and city. The name and city logic is ported from sharc-api's `CinemaMatchScorer`; the street is new. Pure functions, no I/O. |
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

In browser mode, the import asks for a path that the dev server can read, and the
export for a folder.

To run the desktop app and the dev server at the same time, give the dev server
its own data folder: `npm run dev-server -- --data DEV_DATA_FOLDER`. Otherwise
the two compete for the lock on one database file.

## Connect Claude Code

The app serves an MCP endpoint at `http://127.0.0.1:8817/mcp`, in the desktop
app and the dev server alike. Claude Code gets the tool `query`, which runs one
SQL statement in the app's DuckDB and returns at most 1,000 rows, and the fill
tools described in [Let Claude do the review](#let-claude-do-the-review).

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

## What Claude remembers

Claude Code keeps nothing between sessions, and a sandbox forgets even its
setup. So everything Claude needs lives in matchduck, in the app data folder:

- **Decisions and assessments**, with their notes, in `fill.json` and
  `reference.json`. Claude reads earlier ones to decide like cases alike.
- **Notes**, in `knowledge.json`: what Claude and the users learned about the
  data, such as a quirk of a source or a rule of yours. Claude adds notes with
  the `knowledge_add` tool. You read, add, and remove them on the start page
  under **What Claude knows**. Where your note contradicts the built-in rules,
  your note wins.

Claude reads all of it through the `briefing` tool: the rules, the notes, and
the state of the work. The app enforces this. Every tool that changes
something requires the token that `briefing` returns, and the token changes
whenever a note is added or removed. A session that hasn't read the current
briefing can't decide, assess, or add a note.

In a sandbox, connect Claude Code again in every new session with the command
from **Claude Code** on the start page. The token in it stays the same as long
as the app data folder does. Back up that folder: it holds all of this.

## Let Claude do the review

Claude can work through the **Review** and **Differ** tabs of a customer for
you. Its decisions count at once: a number it accepts goes into the export
script. Everything it decides stays marked as the assistant's until you confirm
it, in the app, in the script, and in the report.

What Claude may do, enforced by the app:

- On a review row, accept a candidate's number, or leave the theater without a
  number. It can't type in a number, give a number that another theater has or
  gets, accept a number that the reference disputes, or change your decisions.
- Where it may not accept a number because the reference disputes it or
  another theater has or gets it, suggest the candidate it thinks is this
  cinema. A suggestion changes no number and never goes into the export; you
  accept the number or not.
- On a differing row, record an assessment: the theater's number looks right,
  the reference looks right, or unclear. No number changes.
- Give a one-sentence note with each decision, saying what convinced it.

Before it decides a hard case, Claude reads the theater's context with the
`fill_details` tool: the full source rows of the theater and its candidates,
who else has each candidate's number and why it is disputed, near misses, and
related theaters of the customer. Its note names the fact that decided it. The
tool only reads; it doesn't widen what Claude may decide. Claude can also read
all conflicts of a customer from the view `matchduck_fill_conflicts`.

To start:

1. Connect Claude Code as described in
   [Connect Claude Code](#connect-claude-code), and run the fill for the
   customer.
1. In a terminal, start `claude` and paste this prompt, with the customer's
   name:

   ```
   Call the briefing tool of matchduck first and follow its rules and notes.
   Work through the fill review of the customer CUSTOMER in matchduck, using the
   fill tools. Call fill_customers first. Then read the review rows with
   fill_rows in batches of 20 and decide each one with fill_decide: accept a
   candidate only when you are sure it is the same cinema, choose noNumber when
   the candidate is clearly another venue, suggest a candidate whose number is
   disputed or taken when the details show it is this cinema, and leave the row
   alone when you can't tell. Call fill_details before you decide a hard case. Then do the same for the differs rows with fill_assess. Give
   every decision a one-sentence note on what convinced you. Never change the
   matchduck_fill tables with the query tool. When you are done, summarize how
   many rows you accepted, left without a number, assessed, and left open, and
   list the rows you were least sure about. Save what the next session should
   know with knowledge_add.
   ```

To check what Claude decided:

1. On the **Fill** page, click **More actions** (the **…** button) >
   **Reload decisions**, or switch back to the window. The
   customer card says how many decisions and assessments of the assistant
   aren't confirmed yet.
1. Click **Show them**, or choose **By the assistant** above the list of the
   **Review** or **Differ** tab. Each row shows the assistant's note.
1. For each row, click **Confirm** to keep the decision, **Undo** to remove it,
   or decide the row yourself to replace it.
1. A suggestion shows as **Suggests** with the number, and its candidate is
   marked **AI suggests**. It has no **Confirm**: click **Accept** on that
   candidate to give the theater the number, or decide the row otherwise.
1. When you agree with all of them, click **Confirm all** on the customer card.
   It confirms decisions and assessments, not suggestions.

Until you confirm them, the Export card warns about the numbers that the
assistant accepted, and the script and the report mark them. The report lists
the assistant's suggestion in the reason of a theater that is still open.

## Let Claude assess the reference

Claude can go through the differences between two cinemas on the **Reference**
page and suggest which source is right. Its assessment changes nothing: the
number stays disputed until you confirm it.

For each difference, Claude reads the full rows of both sides in every table of
their source, such as SHARC's hall sheet, who else has the numbers, and the
rows that have the same cinema under another number. Then it records one of:

- **One side is right**: the other source's row is wrong.
- **Both right**: neither row is wrong. The two are one cinema under two names
  or addresses, or two cinemas that only look alike.
- **Unclear**: the data doesn't decide it, and someone checks with the FFA.

To start:

1. Connect Claude Code as described in
   [Connect Claude Code](#connect-claude-code).
1. In a terminal, start `claude` and paste this prompt:

   ```
   Call the briefing tool of matchduck first and follow its rules and notes.
   Work through the reference differences in matchduck. Read them with
   reference_issues in batches of 20. For each one, call reference_details,
   then record your assessment with reference_assess: aRight or bRight only
   when the data shows which row is wrong, bothRight when neither is, and
   unclear when you can't tell. Give every assessment a one-sentence note that
   names the fact that decided it. When you are done, summarize how many you
   assessed each way and list the ones you were least sure about. Save what the
   next session should know with knowledge_add.
   ```

To check what Claude suggested:

1. On the **Reference** page, under **Differences**, choose **By the
   assistant**. Each difference shows Claude's verdict and note, and marks the
   row it finds wrong.
1. For each one, click **Confirm** to settle it, the arrow to remove the
   assessment, or another verdict to decide it yourself. **Details** shows what
   Claude read.
1. When you agree with all of them, click **Confirm all**.
1. On the **Fill** page, click **Run again** for each customer.

What a settled difference does:

- The wrong row moves out of the reference, so the fill no longer offers it as
  a candidate. Every other difference that the row was part of is settled too.
- The difference moves to **Settled**. Remove the assessment there to open it
  again; the row comes back.
- The assessment stays in `reference.json` and applies again after every
  reload, as long as the source still has that number for that cinema.
- In SQL and Beekeeper: the rows that were left out are in
  `matchduck_reference_ignored`, the settled differences in
  `matchduck_reference_settled`.

## Storage

For an in-place upgrade, close Matchduck and back up the entire app data
folder before installing the new version under the same user account.
Keep that folder in place. This Focus update uses the existing database,
customer packages and reference files without conversion.

The app data folder (`%APPDATA%\dev.matchduck.app` on Windows,
`~/.local/share/dev.matchduck.app/` on Linux) holds the database
`matchduck.duckdb`, `settings.json`, `relations.json`, `reference.json` (the
reference sources and the assessments of their differences), `knowledge.json`
(the notes for Claude), `fill.json` (the fill customers, their decisions, and
their assessments), the folder `backups`, and
the MCP token. Imported tables stay in the database until you import the file
again or drop the table with SQL. The JSON files survive deleting the database
file.

matchduck saves `fill.json` and `reference.json` with an atomic write, so a
crash never leaves half a file, and backs them up into `backups` every 10
minutes of work. It keeps the newest 50 backups of each and one per older day.
Every decision and assessment records when it was made (`at`, UTC).

Fill, reference and relation changes run under the database lock. matchduck
prepares the database changes, writes the JSON file, then commits the database
transaction. A failed write rolls back the database changes. If DuckDB rejects
the commit, matchduck restores the previous file and reports any recovery
error. A crash between the file replacement and commit can still leave the two
out of sync.

An empty source reload or a fill run with no theater IDs cannot replace a
nonempty one. File imports commit each table separately, so a failed sheet
leaves its old table in place and the other sheets can still import. Opening
a package or reference file commits all its tables and the rebuilt data together.

- **Last backup and Backups**: on the start page, under **Database**.
  **Backups** lists every backup with what it holds; **Restore** puts one back
  after a confirmation, keeps the file it replaces next to it, and refreshes
  the decisions in the fill tables.
- **Second backup folder**: **Choose**, under **Database**, sets a folder such
  as a network share that gets a copy of each backup; **Remove** stops it. A
  backup that fails is shown there.
- **A broken file**: when `fill.json` or `reference.json` isn't valid JSON,
  every page shows a banner with the error, which names the newest backup.
  **Restore the newest backup** puts it back.

## Fill in a customer's FFA numbers

1. Import the SHARC export (`.xlsx`) and the master data dumps, such as the
   TOBIS `Theater`, `Adresse`, and `Ort` tables: click **+** next to
   **Tables**.
1. On the **Reference** page, click **Add source** for each and pick its
   tables.
1. Import the customer's dump with the customer's source prefix.
1. On the **Fill** page, click **Add customer**, pick the customer's theater
   table, and click **Run**.
1. Read the matcher check: point at the **i** next to the customer. When the
   matcher would have set
   numbers wrongly, look at those theaters under **Differ** before you trust
   the automatic fills.
1. Decide the theaters under **Review**, and reject the automatic fills that
   are wrong. Theaters that you leave open stay unchanged.
1. Click **Export** and choose a folder.
1. On the same day, write the lists that say why each number was filled, with
   the app running, and keep them with the export:

   ```sh
   scripts/fill-evidence.py CUSTOMER --out FOLDER --token-file APP_DATA_FOLDER/mcp-token
   ```

   Send only the `_customer.csv` file. It leaves out the names of other
   customers; the `_INTERNAL` files have them.
1. Run the fill script against the customer's database, for example in SQL
   Server Management Studio. It runs in one transaction and ends with a row of
   `filled`, `skipped`, and `expected`. A theater is skipped when it got a
   number since the dump, or when another theater has the number by now.
1. To take the numbers back, run the undo script.

After a new dump of the customer, import it, change the customer's tables
(**More actions** > **Change tables**) if their names changed, and click
**Run again**. Your decisions are kept.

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
transaction, whenever the keys change or an import replaces a related table. It manages all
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

For frontend tests, use Node 22.22.2 or a supported newer LTS release.
Install the dependencies and headless Chromium once, then run all frontend checks.

```sh
npm ci
npx playwright install chromium --only-shell
npm run test:all
```

- `npm test` runs the Vitest store and Vue Test Utils component tests in jsdom.
- `npm run test:types` checks the application, test and configuration types.
- `npm run test:e2e` builds the Rust dev server and the UI, then runs the
  Playwright workflows in Chromium. Each test starts its own local server with
  a fresh temporary data folder and deletes that folder on teardown. No desktop
  app or running dev server is needed.

Playwright saves traces of failed tests under `test-results/`. Run
`npx playwright show-trace <path-to-trace.zip>` to inspect a failure.

# Task 10: Reference file and customer package

Read [README.md](README.md) first, then
[the decision](../decisions/data-in-out.md). Tasks 8 and 9 are done before you
start: read `decisions_file.rs`, above all the run stamp and `loadDecisions`.

## Goal

The coordinator builds the reference once and sends it as one file. Each
customer goes out as one more file. An ops user opens both and has the same
tables, the same reference, and the same fill as the coordinator, without
importing a dump, picking a column, or downloading DuckDB's `excel` extension.

The reference file carries the sources' own tables, not one flat table. The
fill reads only `matchduck_reference`, but the details of a theater read the
candidates' original rows through `reference.json` (`fill_details.rs`): hall
numbers, `EDINr`, closed flags, notes. And `reference::refresh` deletes every
reference row whose source `reference.json` doesn't define. So the file
carries the tables and the definitions, and the reference is rebuilt from them
on the other side, by the same code as everywhere.

## What to build

A new module `transfer.rs` in `crates/matchduck-core`.

### The file

Both files are DuckDB database files with the extension `.matchduck`:

- the tables, under the names they have in the app's database, with their
  column types;
- a table `matchduck_transfer (key VARCHAR, value VARCHAR)` with one row,
  `manifest`, whose value is JSON.

Write one with `ATTACH '<file>' AS transfer (STORAGE_VERSION 'v1.4.0')`, one
`CREATE TABLE transfer.main.<t> AS FROM main.<t>` per table, and `DETACH`.
Read one with `ATTACH '<file>' AS transfer (READ_ONLY)`. All of it runs on one
connection inside one `with_connection`; `ATTACH` doesn't outlive the
connection that a shared database closes after each command. Quote every
name and path. Write to `<file>.tmp` and rename when it is complete, and
detach in every outcome, so a failure leaves neither a half file nor an
attached database.

Copying tables into the app's database replaces tables of the same name.
DuckDB can't replace a table that a foreign key points to, so take the keys
off before and put them back after, as `Session::import_files` does with
`relations::apply_keys`.

### Reference file

`matchduck_reference_<yyyy-mm-dd>.matchduck`. Tables: every table that a
source in `reference.json` reads (`TheaterSource::tables`). Manifest:

```json
{
  "kind": "matchduckReference",
  "format": 1,
  "appVersion": "0.1.0",
  "createdAt": "2026-12-11T14:32:05Z",
  "reference": { "sources": [ … ], "assessments": { … } },
  "referenceStamp": "1164:…",
  "numbers": { "confirmed": 872, "single": 673, "disputed": 41 },
  "tables": [ { "name": "sharc_2026_12_03_FFA_SHARC_kino_ffanr", "rows": 1164 } ]
}
```

- `reference` is the content of `reference.json`.
- `referenceStamp` is `fill::reference_stamp` over every row, that is, with an
  own table that doesn't exist.
- Exporting fails when a source's table is missing: "Import … again, or
  remove the source, before you export the reference."

Opening one **replaces** the reference; it doesn't merge:

1. Make a backup of `reference.json` (task 8), whatever its age.
1. Copy the tables in.
1. Save the manifest's `reference` as `reference.json`.
1. Rebuild with `reference::load(connection, &store, None)`.
1. Compare the stamp with the manifest's. A difference is a warning: the same
   tables and definitions gave another reference, so this app and the
   coordinator's differ in version.

Tables of sources that the old reference had and the new one lacks stay in
the database. Customers whose run read the old reference show as outdated
through the existing `outdated` text; the result lists them.

### Customer package

`<customer>_package_<yyyy-mm-dd>.matchduck`. Tables: the customer's source
tables (`FillDefinition::source`). Manifest:

```json
{
  "kind": "matchduckCustomer",
  "format": 1,
  "appVersion": "0.1.0",
  "createdAt": "2026-12-11T14:40:00Z",
  "customer": { "name": "TOBIS", "source": { … }, "decisions": { … }, "assessments": { … } },
  "referenceStamp": "1164:…",
  "runStamp": "2217:…",
  "counts": { "theaters": 2217, "hasNumber": 1267, "auto": 98, "review": 127, "none": 725, "differs": 98, "closed": 0 },
  "tables": [ { "name": "tobis_dbo_Theater_2026_12_07_123050", "rows": 2217 } ]
}
```

- `customer` is the customer's entry of `fill.json`, with the decisions and
  assessments it has at that moment, such as an assistant's.
- `referenceStamp` and `runStamp` are those of the customer's last run.
- Creating one fails when the customer has no run, its run is outdated, or a
  table is missing. A package of an old run would promise counts that the
  other side can't reproduce.

Opening one:

1. Refuse when the reference is empty: "Open the reference file first."
1. Copy the tables in.
1. Set the customer with `FillStore::set`, which keeps the decisions of an
   existing customer of that name. Then add the manifest's decisions and
   assessments where there is no local one, as `keepMine` does in task 9, with
   the same checks. Reuse that code.
1. Run the fill.
1. Compare the run stamp and the reference stamp with the manifest's. Each
   difference is a warning that names what differs, with the counts of the
   package and of this run side by side.

### Commands

| Command | Args | Result |
| --- | --- | --- |
| `exportReference` | `{ directory }` | `{ file: string, manifest: ReferenceManifest }` |
| `createPackage` | `{ customer, directory }` | `{ file: string, manifest: CustomerManifest }` |
| `inspectTransferFile` | `{ file }` | `TransferPreview` |
| `openTransferFile` | `{ file }` | `TransferResult` |

```ts
interface TransferPreview {
  kind: "matchduckReference" | "matchduckCustomer";
  createdAt: string;
  appVersion: string;
  tables: { name: string; rows: number; replaces: boolean }[];
  /** Reference file: what this app has now and loses. */
  replacesReference: { sources: string[]; assessments: number } | null;
  /** Reference file: the sources it brings. */
  sources: string[];
  /** Customer package. */
  customer: string | null;
  counts: FillCounts | null;
  decisionsInFile: number;
  /** Customer package: the decisions the customer has here; they are kept. */
  decisionsHere: number;
  /** One sentence each: another app version, a package without a reference here, a reference stamp that differs. */
  warnings: string[];
}
interface TransferResult {
  kind: "matchduckReference" | "matchduckCustomer";
  warnings: string[];
  reference: ReferenceOverview | null;
  /** Reference file: customers whose run is outdated now. */
  outdatedCustomers: string[];
  customer: FillCustomer | null;
  /** Customer package: the manifest's decisions that weren't added, as in task 9. */
  skipped: { theaterId: string; what: "decision" | "assessment"; reason: string }[];
}
```

`inspectTransferFile` changes nothing. Both commands refuse a file without
`matchduck_transfer`, with another `kind`, or with a newer `format`, each with
a sentence that says what the file is instead, as far as that can be told.

## Tests

In-memory databases can't be attached to each other by path; use a temporary
folder and database files, as the tests at the end of `api.rs` do.

- Reference: export from A, open in an empty B. `reference.json`, the rows of
  `matchduck_reference`, the settled differences, and the stamp are equal, and
  the column types of every table are equal.
- A settled difference travels: the row it left out is in
  `matchduck_reference_ignored` in B.
- Opening a reference file over an existing reference replaces it and leaves a
  backup of the old `reference.json`.
- Customer: create in A, open in B after the reference. The run stamp equals
  the manifest's, no warning, and `fillDetails` of a review theater shows a
  candidate's source rows.
- A package opened before any reference is refused.
- A package over an existing customer with decisions: the local ones stay, the
  manifest's are added where there was none.
- A package against another reference: a warning with both sets of counts.
- A table that a foreign key points to is replaced, and the key is back
  afterwards.
- A failing copy leaves no `.tmp` file and no attached database: the next
  command works.
- A plain DuckDB file, and a file with `format: 2`, are refused.

## Check on the real data

With two dev servers on two empty data folders: build the reference from
TOBIS and SHARC in A, export it, run the fill for `TOBIS`, create the package.
Open both in B. Put in your report: the sizes of the two files, both stamps on
both sides, the warnings (there should be none), and the result of `diff` on
the fill scripts of A and B without their header lines.

## Out of scope

The UI (task 11), `knowledge.json`, the matching matrix, and a flat export of
the reference for Excel: the view `ffa_reference` has one row per number, and
a file of it is a later, separate export.

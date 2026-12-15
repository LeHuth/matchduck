# Data in, decisions out, and recovery for several ops users

> 2026-12-11 · repos: matchduck · status: accepted

## The decision

matchduck moves work between machines as three files: a **reference file**
that the coordinator builds once, a **customer package** per customer, and a
**decisions file** per customer that comes back. Decisions are also backed up
on the machine as they are made.

This is easy to change later: the files are a layer over `fill.json`,
`reference.json`, and the tables, which stay as they are. The pressure is the
rollout to the ops users, who each get some of the VS customers.

## What "good" means

1. An ops user does few steps and never opens the data folder.
1. Any single failure, such as a broken file, a dead PC, or a wrong click,
   costs minutes of work, and a restore gives the same script or says what
   changed.
1. Everyone fills against the same reference with the same matcher.
1. The build cost fits the end of the project.

## Findings

From the code:

- **The script is more than the decisions.** `matchduck_fill_result` is the
  accepted decisions plus every automatic proposal that nobody rejected
  (`fill.rs`, the result view). The proposals depend on the dump, the
  reference with its settled differences, and the matcher. Customer data plus
  decisions restores the work only when those are the same. Each run stores a
  reference stamp (`fill::reference_stamp`), so that can be checked.
- **`fill.json` can be lost in one write.** It holds every customer, and each
  decision rewrites it with a plain `fs::write` (`json_file.rs`). A crash in
  that write leaves invalid JSON. There is no copy and no history.
- **A decision can be lost without a crash.** Each command loads `fill.json`
  before it takes the database lock (`change_fill_row` in `api.rs`), and the
  MCP endpoint runs on its own thread. An assistant's decision and a person's
  click at the same moment both load the file, and the later save drops the
  earlier one.
- **A decision knows only its theater ID.** A file of decisions loaded for the
  wrong customer or the wrong dump would apply silently. A decision has no
  time either (`Decided` in `fill.rs`).
- **Restoring already half works.** `run_fill` keeps the decisions of a
  customer of the same name and mirrors them again, as long as the tables have
  the same names.
- **The fill reads one table, the details read many.** A run reads only
  `matchduck_reference`. The details of a theater read the candidates'
  original rows through `reference.json` (`fill_details.rs`): hall numbers,
  `EDINr`, closed flags, notes. Without the source tables each candidate shows
  "The table … doesn't exist any more".
- **A reference without its sources doesn't survive.** `reference::refresh`
  deletes every reference row whose source `reference.json` doesn't define.
- **The reference is per machine.** Settled differences live in
  `reference.json`. Ops users who build their own reference get different
  automatic fills.
- **Importing the SHARC workbook needs the internet once.** DuckDB downloads
  its `excel` extension from duckdb.org on first use (`file_import.rs`).
- **The review is days of work.** `docs/VS_FFA_PERCENTAGE.json` lists 852 to
  2,464 theaters without a number per database.
- **The matrix from a match can't see the fill.** It matches the customer's
  dump with SHARC on the FFA number (`matrix.rs`), and the dump has no filled
  numbers. It needs a new dump after the scripts ran, or the fill result.
- **The export needs no change.** Every `UPDATE` is guarded per row, and the
  duplicate check covers what the VS trigger `TRG_Theater_Update` rejects.

From a throwaway probe on the real TOBIS and SHARC data, with two dev servers
on two empty data folders, both the Linux build of this devcontainer:

- **Tables travel in an attached DuckDB file.** `ATTACH … (STORAGE_VERSION
  'v1.4.0')`, one `CREATE TABLE … AS` per table, `DETACH`; read back with
  `ATTACH … (READ_ONLY)`. Five tables with 14,140 rows gave a file of 2.1 MB.
  Row counts and column types were equal on the other side, a JSON manifest in
  a table of the file came back unchanged, and DuckDB downloaded no extension.
- **The run is repeatable.** Two runs on one machine, and a run on the second
  machine after copying the tables, `reference.json`, and `fill.json`, gave
  the same reference stamp and the same hash over every theater's status and
  proposal.
- **The restore gives the same script.** With five accepted review rows and
  two rejected automatic fills, the second machine exported 101 fills like the
  first. The fill script, the undo script, the report, and the conflicts were
  equal apart from the header lines.
- **The details work on the other side.** A candidate's source rows and the
  facts were there after the transfer.
- **`ATTACH` lasts one connection.** With the database shared, each command
  opens its own connection, so a transfer runs inside one command.

Not checked: a file written on Linux and opened on Windows, and whether
DuckDB's `hash` gives the same stamp on both. See the open questions.

## Options considered

**A. Hand-carry the data folder.** The coordinator prepares a data folder per
ops user and zips it; they unzip it into `%APPDATA%\dev.matchduck.app` and
send `fill.json` back. No code. Ops users work in a hidden folder, the folder
carries the coordinator's MCP token, and nothing fixes the fragile file or
checks the reference.

**B. Files with buttons.** The app writes and opens a reference file, a
customer package, and a decisions file, each with a manifest, and checks them
against each other. Atomic writes and backups come with it. Medium build cost.
It would have failed if the files couldn't carry the tables that the details
read; the probe showed that they can.

**C. Workspace on a shared folder.** The data folder becomes a folder per user
on a network share. Decisions land there at once. A small setting to build.
DuckDB over SMB is slow and its lock unreliable, and the non-atomic write gets
worse there.

**D. One central instance.** The dev server and the UI on one internal
machine, used in a browser. No distribution, no merging, one backup. It breaks
the premise that decisions are made on the users' machines, and needs
sign-in, the lost-update fix, and a host.

| | A folder | B files | C share | D central |
| --- | --- | --- | --- | --- |
| Ops effort | high, hidden folder | low | low | lowest |
| Recovery | by hand, unchecked | checked, with backups | continuous, if the share holds | one backup |
| Same reference for all | if nobody rebuilds | yes, checked by stamp | yes | yes |
| Build cost | none | medium | small | medium, plus a host |

## Recommendation

**B**, as chosen on 2026-12-11, with these parts:

- **Reference file.** The sources' tables, their definitions, and the settled
  differences, in one DuckDB file. Opening it replaces the reference and
  rebuilds it from the tables, by the code that builds it everywhere. It is
  the "standard reference": built once, opened by everyone, sent again only
  when it changes. One flat table was considered and dropped, because the
  details and `reference::refresh` need the sources.
- **Customer package.** The customer's tables, its fill definition, and the
  decisions made so far, such as an assistant's, with the stamps and counts of
  the run. Opening it runs the fill and compares.
- **Decisions file.** JSON, readable and small: each decision with its time
  and the theater's name and address, and the numbers the script sets. Loading
  checks each entry against the theater here and reports every difference.
  Every export writes one as a fifth file.
- **Safety net.** Atomic writes, load and save under one lock, a backup every
  10 minutes of work, an optional second backup folder, and a way back from a
  broken file.
- **Who does what.** The coordinator builds the reference and the packages.
  Ops users export the script themselves and send the export folder back. The
  coordinator collects the folders.
- **A decision is by a person or the assistant.** No user name.
- **Ops users see the whole app.** No reduced view.

D would win if ops users couldn't install the app or pass files around, and an
internal host with sign-in were available. C would win if a fast, reliable
share existed and the file exchange proved too much for the ops users.

## Open questions

- **Linux to Windows.** The probe ran on one platform. Whether a `.matchduck`
  file from the coordinator's Linux build opens on an ops user's Windows
  build, and gives the same stamps, takes five minutes on the first Windows
  install: open the reference file and compare the stamp. If the stamps differ
  and the rows don't, the stamp needs a hash that matchduck computes itself.
- **How the app reaches the ops users**, and how a later build replaces it.
  The manifest carries the app version, and a difference is a warning. Not
  decided here.
- **The matrix from the fill result.** Built on 2026-12-14 for a customer
  that has a run on this machine: **Add to matrix** on the Fill page pairs by
  `matchduck_fill.current_ffa`, or else `matchduck_fill_result.ffa_nr`
  (`matrix::add_from_fill`). Still parked: the matrix from a collected
  decisions file alone, without the run. Its `result` holds each theater's
  final number, so nothing collected now is missing later.
- **The same cinema decided differently for two customers.** Nothing compares
  customers yet. The collected decisions files make it possible later.
- **A flat export of the reference** for Excel, from the view `ffa_reference`.
  Parked; it isn't a transfer file.

## Disagreements

- **Who exports the script.** The recommendation was that ops users send only
  the decisions file and the coordinator exports, so that one machine holds
  every customer and each hand-in is a backup. Decided otherwise: ops users
  export. What the recommendation was for is kept by writing the decisions
  file with every export and collecting the folders.

## Next steps

1. [Task 8](../tasks/08-safety-net.md): safety net. First, because it protects
   work from the day it ships and the other tasks save through it.
1. [Task 9](../tasks/09-decisions-file.md): decisions file.
1. [Task 10](../tasks/10-transfer-files.md): reference file and customer
   package.
1. [Task 11](../tasks/11-team-ui.md): UI, guide, and the restore drill on two
   empty data folders. The drill is the acceptance test of this decision.
1. On the first Windows install, settle the first open question before the
   packages go out.

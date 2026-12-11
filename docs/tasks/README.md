# FFA fill-in: task briefs

Seven tasks that take matchduck from "match two tables on a key" to the full
pipeline: load a customer dump, fill in missing FFA numbers from a reference,
and export a SQL script for the customer's database.

Read this file first, then your task file. Each task file is self-contained
apart from what is written here.

## Goal

VS (the distribution software) has one MSSQL database per customer. Its
`Theater` table has a column `FFANr`, which is `0` for many theaters. We build
a reference of FFA numbers from our own SHARC data and the TOBIS master data,
match a customer's theaters without a number against it by name and address,
and write a T-SQL script that sets the missing numbers.

```
customer dump (.sql) ─┐
                      ├─> import ─> fill-in (match vs. reference) ─> review ─> export .sql
SHARC export (.xlsx) ─┤                         ▲
TOBIS dump (.sql) ────┴─> reference ────────────┘
```

## Decisions that are fixed

- **Never overwrite.** A theater whose `FFANr` is not `0` is never changed, in
  the app and in the exported script. Every `UPDATE` carries the guard in its
  `WHERE` clause, so it holds even if the customer database changed after the
  dump.
- **Differences are flagged, not fixed.** Where a customer's existing number
  disagrees with the reference, or the reference sources disagree with each
  other, matchduck lists it. It changes nothing.
- **No number** means `0`, `NULL`, an empty text, or `-` (SHARC writes `-`).
- **Uncertain matches go to a person.** Only a unique, confident match is
  filled automatically. Everything else waits for a decision in the review.
- TOBIS is a reference source and also the first customer to fill.
- **One way to judge a name.** The name and city comparison is ported from
  sharc-api's `CinemaMatchScorer` (task 2), not invented again. matchduck adds
  the street, which trailer order lists don't have.

## Tasks and order

| # | Task | Depends on | Touches |
| --- | --- | --- | --- |
| 1 | [Import T-SQL dumps](01-sql-dump-import.md) | none | `matchduck-core` (import), small frontend change |
| 2 | [Name and address matching core](02-address-matching-core.md) | none | new crate `crates/address-match` |
| 3 | [FFA reference](03-ffa-reference.md) | 1, 2 | `matchduck-core` |
| 4 | [Fill-in](04-fill-in.md) | 3 | `matchduck-core` |
| 5 | [Export](05-export.md) | 4 | `matchduck-core` |
| 6 | [Reference page](06-reference-ui.md) | 3 | `src/` |
| 7 | [Fill page, export, README](07-fill-ui.md) | 4, 6, contract of 5 | `src/`, `README.md` |

The project isn't a git repository, so there are no worktrees: agents share one
working tree. Run the tasks in these waves, and never two tasks that compile
the same crate or edit the same frontend files at once:

1. Tasks 1 and 2 together (different crates).
2. Task 3.
3. Tasks 4 and 6 together (Rust and frontend).
4. Tasks 5 and 7 together (Rust and frontend; 7 codes against the contract in
   the task 5 brief).
5. End-to-end check on the real data (see the end of this file).

## Data

The real data is in `/workspace/sharc_dev_data/VS_DATA`. Read it, never change
it, and never copy it into the repository: tests use small made-up fixtures.
Cinema names and addresses in the briefs are public venue data and fine to use
in tests.

| File | Contents |
| --- | --- |
| `dbo_Theater_2026-12-07_123050.sql` | TOBIS `Theater`, 2,217 rows, one per house |
| `dbo_Adresse_2026-12-07_123050.sql` | TOBIS `Adresse`, 5,734 rows (`Strasse`, `PLZ`, `OrtID`) |
| `dbo_Ort_2026-12-07_123050.sql` | TOBIS `Ort`, 1,510 rows (`Ort`) |
| `sharc/2026-12-03 FFA SHARC.xlsx` | SHARC export: sheets `kino_ffanr`, `saal_ffanr`, and an empty `Tabelle1` |

Measured on 2026-12-07 with a throwaway prototype:

- **TOBIS:** 1,267 of 2,217 theaters have an `FFANr` (57%), 950 have `0`. The
  address is `Theater.AdresseID → Adresse`, the town `Adresse.OrtID → Ort`.
  `AdresseID 0` is a placeholder row (`<ohne>`), `OrtID 0` is `<ohne Ort>`.
  Three numbers are used by two theaters each. About 200 of the theaters
  without a number look like open-air or special venues.
- **SHARC `kino_ffanr`:** 1,164 cinemas, columns `Kino ID`, `Kino Name`,
  `Straße`, `Stadt`, `FFA ID`. 1,163 have a number, one has `-`. No postal
  code. Ten numbers are used by two cinemas each. Values carry stray
  whitespace and tabs.
- **SHARC `saal_ffanr`:** 3,515 rows, one per hall, columns `Kino ID`,
  `Kino Name`, `Strasse`, `Stadt`, `Kino FFA ID`, `Saal Name`, `Saal FFA ID`,
  `Saal EDI`. It has 13 cinemas that `kino_ffanr` lacks; `kino_ffanr` has 175
  that this sheet lacks. Where both have a cinema, the numbers agree.
- **Overlap:** 1,264 distinct numbers in TOBIS, 1,153 in SHARC, 872 in both,
  1,545 in total.
- **Number shapes:** almost all have 4 digits. 7-digit numbers (`1000495`) are
  real, mostly open-air venues. A 6-digit number (`381501`) is a hall
  number in the cinema field: the 4-digit cinema number plus a 2-digit hall.
  Others (`4`, `419`, `15130`) are typing errors.
- **Same number, different address:** of 860 numbers that both sources hold
  exactly once, 158 have clearly different addresses. Many SHARC rows seem to
  hold an operator's or postal address, so address disagreement is common and
  the name has to carry weight.
- **Same address, different cinema:** several cinemas share one building and
  have different numbers (`EM` and `Gloria`, Bolzstr. 4, Stuttgart). The
  address alone never proves a match.
- **Prototype result:** a crude rule (same town, street similar, house number
  or name agrees) decided 491 of the 860 known pairs, 484 right and 7 wrong.
  All 7 were another cinema at the same address. For TOBIS theaters without a
  number it found 114 confident fills and 25 for review; 22 of the 114 proposed
  a number that another TOBIS theater already has.

## How the code is organised

Read the root `README.md` (features, project layout) before you start.

- All logic is Rust, in `crates/matchduck-core`. Vue only shows what Rust
  returns. Every command is a `match` arm in `Session::handle`
  (`src/api.rs`), with a `#[derive(Deserialize)]` args struct and a
  `#[derive(Serialize)] #[serde(rename_all = "camelCase")]` result.
- Database access goes through
  `self.database.with_connection(Access::Read | Access::Write, …)`. Changes of
  several statements run inside `database::in_transaction`.
- Tables that the app owns are named `matchduck_…`. Files that the app owns
  are JSON in the data folder, read and written with `json_file::load` and
  `json_file::save` (see `relations.json`), so they survive deleting the
  database file.
- Quote identifiers with `catalog::quote_identifier` and literals with
  `matching::quote_literal`. Table and column names compare
  case-insensitively.
- Errors a user reads are `Error::Match(String)` or a new variant of
  `error::Error`; write them as a full sentence that says what to do.
- Tests live in a `#[cfg(test)] mod tests` at the end of the file, use
  `Connection::open_in_memory()` and a few inline rows, and assert on readable
  strings. Follow `matching.rs` and `matrix.rs`.
- Frontend: one reactive `state` in `src/store.ts`, commands in `src/api.ts`,
  types in `src/types.ts` (camelCase mirrors of the Rust structs), pages as
  members of the `Page` union switched in `App.vue`, navigation in
  `components/TableSidebar.vue`, styles in `src/styles.css`.
- Each file starts with a `//!` paragraph saying what it does. Beyond that,
  keep comments to a minimum: a short doc line on public items, and an inline
  comment only for a rule that isn't obvious from the code.

## Rules for every task

- **Never commit or push.** Leave all changes in the working tree
  (`/workspace/AGENTS.md`).
- Stay inside your task's files. If you need a change in another task's area,
  make the smallest one and name it in your report.
- Don't change the command contracts in the briefs without saying so in your
  report: other tasks code against them.
- Don't edit the root `README.md`; task 7 does that from your report.
- Add a crate only when the brief names it or you can't reasonably do without.

## Toolchain

This devcontainer has no Rust after a rebuild. The person who starts the tasks
installs it once before wave 1:

```
curl https://sh.rustup.rs | sh -s -- -y --profile minimal
export PATH=$HOME/.cargo/bin:$PATH
```

- **At most 4 compiler jobs.** The machine is a shared desktop. After
  installing Rust, write `[build]` / `jobs = 4` to `~/.cargo/config.toml`, and
  never pass a higher `-j`. Never run two cargo builds at once.
- The Tauri crate can't link here (no webkit). Don't run
  `cargo test --workspace`. Use `cargo test -p matchduck-core`,
  `cargo test -p address-match`, and `cargo build -p dev-server`.
- The first build of `matchduck-core` compiles DuckDB and takes several
  minutes.
- The tests that import `.xlsx` files download DuckDB's `excel` extension on
  first use. If they fail without network, say so; they aren't yours.
- Frontend: `npm install` once, then `npx vue-tsc --noEmit` and
  `npm run build`.
- To try commands against the real data, run the dev server with its own data
  folder and call it:

  ```
  cargo run -p dev-server -- --port 8817 --data SCRATCH_FOLDER
  curl -s -X POST localhost:8817/api/importFiles -H 'Content-Type: application/json' \
    -d '{"paths":["/workspace/sharc_dev_data/VS_DATA/dbo_Ort_2026-12-07_123050.sql"],"prefix":"tobis"}'
  ```

  Only one agent can use port 8817; pass another `--port` if it's taken.

## Report

End with a short report: what you built, the commands and types you added
(only where they differ from the brief), the test results as printed, the
numbers you measured on the real data, what you left open, and two or three
sentences for the root README.

## After all tasks: end-to-end check

1. Import the three TOBIS files with prefix `tobis` and the SHARC workbook with
   prefix `sharc`.
1. Add both as reference sources. Compare the counts with the Data section.
1. Run the fill for customer `TOBIS`. Expect on the order of 100 automatic
   fills, and the self-check to report almost no wrong fills.
1. Export. Check by reading the script that every `UPDATE` carries the
   `FFANr = 0` guard and that no theater with a number appears in an `UPDATE`.

## Second round: data in and out (tasks 8 to 11)

The fill works on one machine. These tasks let a coordinator hand customers to
several ops users and get their work back, and make every decision
recoverable. Read [the decision](../decisions/data-in-out.md) first: it says
what was chosen, what was measured, and what stays open.

Three files travel between machines:

| File | Contents | Made by | Opened by |
| --- | --- | --- | --- |
| Reference file (`.matchduck`) | The reference sources' tables, their definitions, the settled differences | coordinator, once | everyone |
| Customer package (`.matchduck`) | One customer's tables, its fill definition, decisions made so far | coordinator, per customer | the ops user who has that customer |
| Decisions file (`.json`) | One customer's decisions, assessments, and the numbers the script sets | ops user, with every export | coordinator, and the ops user to restore |

| # | Task | Depends on | Touches |
| --- | --- | --- | --- |
| 8 | [Safety net for decisions](08-safety-net.md) | none | `matchduck-core` |
| 9 | [Decisions file](09-decisions-file.md) | 8 | `matchduck-core` |
| 10 | [Reference file and customer package](10-transfer-files.md) | 9 | `matchduck-core` |
| 11 | [Team files in the UI, guide, restore drill](11-team-ui.md) | 8, 9, contract of 10 | `src/`, `docs/guide.md`, `README.md` |

Tasks 8, 9, and 10 compile the same crate, so they run one after the other.
Task 11 can start with task 10 and ends with the restore drill, after it.

Everything above still holds, with two changes:

- The project is a git repository now. The rule stays: never commit or push.
- `target/` can hold a build from another machine, which doesn't run here and
  which a build from here would replace. Build into your own folder:
  `CARGO_TARGET_DIR=SCRATCH_FOLDER/target cargo build -p dev-server`. Ask the
  person who started you before the first build; DuckDB compiles for several
  minutes.

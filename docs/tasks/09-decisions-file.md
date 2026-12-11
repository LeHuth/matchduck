# Task 9: Decisions file

Read [README.md](README.md) first, then
[the decision](../decisions/data-in-out.md). Task 8 is done before you start:
decisions have `at`, and `fill.json` is saved atomically under the lock.

## Goal

A customer's decisions leave the app as one file and come back from it, on the
same machine or another. This is how an ops user's work is restored after a
failure, and how it reaches the person who collects the results.

A decision is keyed by the customer's theater ID alone, so a file loaded for
the wrong customer or the wrong dump would apply silently. And the script is
more than the decisions: `matchduck_fill_result` also holds every automatic
proposal that nobody rejected, which depends on the dump, the reference, and
the matcher. So the file says what each decision was made about and what the
script set, and loading it reports every difference.

## What to build

A new module `decisions_file.rs` in `crates/matchduck-core`.

### Stamps

- **Reference stamp:** `reference_stamp` in `fill.rs`, as stored per run in
  `matchduck_fill_runs`. It exists.
- **Run stamp:** new. One value for what a run decided, built like the
  reference stamp: the count of the customer's rows in `matchduck_fill`, and
  the sum of `hash(theater_id, status, proposed_ffa, name, street,
  postal_code, city)` over them. Two runs with the same stamp read the same
  theaters and gave them the same status and proposal. Store it in
  `matchduck_fill_runs` as `run_stamp`, added to an older table, and return it
  in `FillCustomer` as `runStamp`.

### The file

`<customer>_decisions_<yyyy-mm-dd>.json`, UTF-8 without a byte-order mark,
pretty-printed, written like every JSON file of the app. The customer name
becomes a file name through `file_import::sanitize_name`.

```json
{
  "kind": "matchduckDecisions",
  "format": 1,
  "appVersion": "0.1.0",
  "savedAt": "2026-12-11T14:32:05Z",
  "customer": "TOBIS",
  "source": { "kind": "vs", "theater": "tobis_dbo_Theater_2026_12_07_123050", "address": "…", "city": "…" },
  "ranAt": "2026-12-11T09:10:44Z",
  "referenceStamp": "1164:…",
  "runStamp": "2217:…",
  "decisions": {
    "58": {
      "kind": "accept", "ffaNr": 2098, "by": "person", "confirmed": true, "note": null,
      "at": "2026-12-11T13:02:11Z",
      "theater": { "name": "Kinocenter Gernsbach", "street": "Bleichstr.40", "postalCode": "76593", "city": "Gernsbach" }
    }
  },
  "assessments": {
    "730": { "verdict": "referenceRight", "by": "person", "confirmed": true, "note": null, "at": "…", "theater": { … } }
  },
  "result": [
    { "theaterId": "58", "ffaNr": 2098, "origin": "manual" }
  ]
}
```

- `decisions` and `assessments` are the customer's entries of `fill.json`,
  each with the theater's name and address from the last run. An entry whose
  theater the last run didn't read has `"theater": null`.
- `result` is `matchduck_fill_result` for the customer: every number the
  script would set, with its origin. It makes the file enough to know each
  theater's final number without running anything.
- Saving fails when the customer has no run.

### Saving

`saveDecisions` writes the file into a folder. `exportFill` also writes it,
next to its four files, as `<customer>_ffa_fill_<date>_decisions.json`, from
the same function, and returns the path in `ExportResult` as `decisions`.

### Loading

`loadDecisions` reads a file and applies it in one of three modes:

| Mode | What it does |
| --- | --- |
| `preview` | Changes nothing; returns the report. |
| `fileWins` | Each entry of the file replaces the local one. Local entries that the file lacks stay. |
| `keepMine` | Each entry of the file is added only where there is no local one. |

Per entry of the file, in this order:

1. **Skip** it when the theater isn't in the customer's last run, or its name
   or address differs from the file's `theater`. Compare the four fields
   trimmed and without case; `null` and an empty text are equal. The reason
   names both sides: "Theater 58 is Kinocenter Gernsbach, Bleichstr.40 here
   and was Rex, Hauptstr. 1 in the file."
1. **Skip** an accept that `fill::decide` would refuse: the theater has a
   number now, is closed, or the number isn't an FFA number. Use the same
   checks, not copies of them.
1. Otherwise it is **same** (equal to the local entry, ignoring `at`), **new**
   (no local entry), or a **conflict** (a different local entry). The mode
   decides what happens to a conflict.

An entry keeps its `by`, `confirmed`, `note`, and `at` from the file: loading
isn't deciding again. Everything is applied and saved once, then mirrored with
`fill::mirror_decisions`.

Refuse the whole file, with a sentence that says what to do, when:

- `kind` isn't `matchduckDecisions`, or `format` is newer than this version
  knows;
- there is no fill customer of that name, or it has no run: "Open the package
  of TOBIS first, then load its decisions."

A different `appVersion`, `referenceStamp`, or `runStamp` doesn't refuse the
file. It is reported, because the automatic fills may then differ.

### Commands

| Command | Args | Result |
| --- | --- | --- |
| `saveDecisions` | `{ customer, directory }` | `{ file: string, decisions: number, assessments: number }` |
| `loadDecisions` | `{ file, mode }` | `LoadReport` |

```ts
interface LoadReport {
  customer: string;
  savedAt: string;
  mode: "preview" | "fileWins" | "keepMine";
  decisions: LoadCounts;
  assessments: LoadCounts;
  skipped: { theaterId: string; what: "decision" | "assessment"; reason: string }[];
  /** One sentence each, when the app version, the reference, or the run differs from the file's. */
  warnings: string[];
  /** Theaters whose number in the script differs from the file's `result`, after the mode is applied. */
  resultDifferences: { theaterId: string; name: string; inFile: number | null; here: number | null }[];
  customerSummary: FillCustomer;   // after the load; unchanged for preview
}
interface LoadCounts { inFile: number; new: number; same: number; conflicts: number; skipped: number }
```

For `preview`, `resultDifferences` is what it would be after `fileWins`.

## Tests

Build runs through `fill::run` on an in-memory database, as `export.rs` does.

- Save, clear every decision, load with `fileWins`: `fill.json` equals what it
  was, `at` included, and `resultDifferences` is empty.
- `preview` changes neither `fill.json` nor the tables.
- A conflict: `fileWins` takes the file's entry, `keepMine` keeps the local
  one; both count it under `conflicts`.
- A file for a theater whose name changed in the dump is skipped with a reason
  that names both names; the other entries are applied.
- An accept for a theater that has a number now is skipped.
- An assistant's unconfirmed accept stays unconfirmed after loading.
- A file of another customer name, a file with `format: 2`, and a customer
  without a run are refused, each with its own sentence.
- A changed reference between save and load: a warning, and a theater that was
  filled automatically in the file and is in review here appears in
  `resultDifferences`.
- `exportFill` writes five files, and its decisions file loads.

## Check on the real data

Run the fill for `TOBIS`, decide ten review rows, and export. In a second,
empty data folder: import the same files, add the same reference sources, run
the fill, and load the decisions file. Put in your report: the `LoadReport`
counts, and the result of `diff` on the two fill scripts without their header
lines. They must be equal.

## Out of scope

The UI (task 11), and merging the decisions of two people for one customer
beyond the two modes: the customers are divided between the ops users.

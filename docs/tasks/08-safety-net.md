# Task 8: Safety net for decisions

Read [README.md](README.md) first, then
[the decision](../decisions/data-in-out.md). No other task of this wave is
done before you start.

## Goal

A person's decisions survive a crash, a broken file, and a wrong click. Today
`fill.json` holds every customer's decisions in one file, and each decision
rewrites the whole file with a plain `fs::write` (`json_file.rs`). A crash in
the middle of that write leaves invalid JSON, and every decision of every
customer is gone: there is no second copy.

## What to build

All in `crates/matchduck-core`.

### Atomic writes

`json_file::save` writes to `<file>.tmp` in the same folder, flushes it to
disk (`sync_all`), and renames it over the target. `fs::rename` replaces an
existing file on Windows and Linux alike. Every JSON file of the app goes
through this function, so all of them get it.

### One writer at a time

Every command that changes `fill.json` or `reference.json` loads the file
before it takes the database lock (`change_fill_row`, `run_fill`,
`confirm_fill`, `remove_fill_customer`, and their reference counterparts in
`api.rs`). The MCP endpoint runs on its own thread, so an assistant's decision
and a person's click can both load the file, and the later save drops the
earlier decision.

Move the load inside the lock: load, change, and save happen while
`Database::with_connection` holds its mutex. Don't add a second lock.

### When a decision was made

`Decided` and `Assessment` in `fill.rs`, and `StoredAssessment` in
`reference.rs`, get `at: Option<String>`: the UTC time as
`2026-12-11T14:32:05Z`, set whenever a person or the assistant decides,
assesses, or confirms. A file without `at` loads as `None`. Mirror it into
`matchduck_fill_decisions` and `matchduck_fill_assessments` as a `decided_at`
column, added to an older table the way `LATER_DECISION_COLUMNS` does.

No user name: who decided stays `person` or `assistant`.

### Backups

A folder `backups` in the data folder holds copies of `fill.json` and
`reference.json`, named `fill_2026-12-11_143205.json` and
`reference_2026-12-11_143205.json` (UTC).

- After a save of one of the two files, copy it when its newest backup is more
  than 10 minutes old or there is none. The copy is written like any JSON
  file: `.tmp`, then rename.
- Then prune, per file kind: keep the newest 50, and of the older ones the
  last of each day.
- A failing backup never fails the command. Remember the failure in the
  session and report it in `status` (see below).
- **Second folder.** `Settings` gets `backup_folder: Option<PathBuf>`. When it
  is set, each backup is also copied there, under the same name, and pruned by
  the same rule. This is for a network share or a synced folder, so it is
  expected to be missing at times: a failure is reported, not raised.

### A broken file

When `fill.json` or `reference.json` isn't valid JSON, the app must stay
usable and say what to do.

- `Error::InvalidJsonFile`'s message names the newest backup of that file and
  when it was saved, or says that there is none.
- `restoreBackup` moves the current file to `<file>.broken-<timestamp>`, never
  deleting it, copies the backup into place, and mirrors the restored
  decisions into the fill tables of every customer that has a run.

### Commands

| Command | Args | Result |
| --- | --- | --- |
| `listBackups` | `{}` | `Backup[]`, newest first |
| `restoreBackup` | `{ name }` | `Backup[]` |
| `setBackupFolder` | `{ folder: string \| null }` | `Status` |

```ts
interface Backup {
  name: string;               // fill_2026-12-11_143205.json
  kind: "fill" | "reference";
  savedAt: string;            // UTC, as in the name
  customers: number;          // fill: customers in the file; reference: sources
  decisions: number;          // fill: decisions and assessments; reference: assessments
}
```

`Status` gets `backupFolder: string | null`, `lastBackupAt: string | null`,
and `backupProblem: string | null`: one sentence, such as "The backup to
`\\server\share\matchduck` failed at 14:32: the folder isn't there."

`restoreBackup` takes a name from `listBackups` only. Refuse anything with a
path separator.

## Tests

Use a temporary data folder, as the tests at the end of `api.rs` do.

- A save leaves no `.tmp` file, and the target is valid JSON after a save that
  replaces an existing file.
- Two decisions within 10 minutes give one backup; a decision after the clock
  moved 11 minutes gives a second. Take the time through a parameter, so the
  test doesn't sleep.
- Pruning: 60 backups over three days leave the newest 50 plus the last of
  each older day.
- A missing second folder: the decision is saved, `backupProblem` says why.
- A truncated `fill.json`: `fillOverview` fails with a message that names the
  newest backup; `restoreBackup` brings the decisions back, the broken file is
  kept under its new name, and `matchduck_fill_result` shows the restored
  accept.
- A decision made by `decideFill` has `at`; a `fill.json` without `at` loads.
- `restoreBackup` refuses `../fill.json`.

## Check on the real data

Run the fill for `TOBIS`, accept three theaters, truncate `fill.json` by hand
to half its length, and restore. Put the counts before and after in your
report.

## Out of scope

The UI (task 11), saving and loading decisions as a file (task 9), and backups
of the database file: its tables come back from the reference file and the
customer package (task 10).

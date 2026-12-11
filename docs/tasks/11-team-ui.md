# Task 11: Team files in the UI, guide, and restore drill

Read [README.md](README.md) first, then
[the decision](../decisions/data-in-out.md). Tasks 8 and 9 are done before you
start. Task 10 may run at the same time in `crates/matchduck-core`: code
against its brief, and test once it has finished. The commands are in
[08-safety-net.md](08-safety-net.md), [09-decisions-file.md](09-decisions-file.md),
and [10-transfer-files.md](10-transfer-files.md); where the code differs from a
brief, the code wins. Stay in `src/`, `docs/guide.md`, and the root
`README.md`.

Read `docs/DESIGN.md` before you build anything visible, and reuse
`ModalDialog.vue`, `ImportReport.vue`'s list style, and the cards of
`StartView.vue`. No new visual patterns.

## Goal

Two kinds of people use the same app. The **coordinator** builds the reference
once, prepares a package per customer, and collects the results. An **ops
user** opens the files they were sent, works through the review, exports, and
sends the export folder back. Neither ever opens the data folder by hand.

## What to build

### Opening a file

One way in for all three files: the reference file and the customer package
(`.matchduck`), and the decisions file (`.json`).

- **Start page:** a card **Team files** with **Open a file**, and one sentence
  on what each file is.
- **Drop on the window:** route by extension. `.matchduck` and `.json` go
  here; everything else opens the import dialog as today. A `.json` that isn't
  a decisions file gives that command's error, not the import dialog.
- `pickFiles.ts`: a picker for these two extensions. In browser mode, a typed
  path, as for the import.

Opening always shows a dialog first, from `inspectTransferFile` or
`loadDecisions` with `preview`, and changes nothing until the person confirms.

| File | The dialog says | Buttons |
| --- | --- | --- |
| Reference file | When it was made, its sources and counts, and what it replaces: the sources and the settled differences that this app has now. | **Replace the reference**, **Cancel** |
| Customer package | The customer, the theaters, how many decisions it brings, and whether the customer exists here with decisions (they are kept). Any warning of the command. | **Open**, **Cancel** |
| Decisions file | The customer, when it was saved, the counts of new, same, conflicting, and skipped entries, the warnings, and how many numbers of the script would differ. | **Load, the file wins**, **Load, keep mine**, **Cancel** |

After a reference file, go to the **Reference** page; after a package or a
decisions file, to the **Fill** page with that customer selected. Show the
command's report there until dismissed: the skipped entries with their
reasons, and the result differences, as lists. A warning never disappears on
its own.

When there are no conflicts, the decisions dialog has one button, **Load**.

### Writing a file

Each asks for a folder with `pickDirectory`, as the export does, and then
names the file it wrote.

- **Reference** page: **Export reference**, next to **Reload all**.
- **Fill** page, customer card: **Create package** and **Save decisions**.
- **Export** card: list the decisions file as the fifth file, and say in one
  sentence that the folder is what goes back to the coordinator.

### Backups

- **Start page**, under **Database**: when the last backup was made, the
  backup folder with **Choose** and **Remove**, and `backupProblem` when set.
  **Backups** opens a dialog with the list from `listBackups` and **Restore**
  per row, behind one confirmation that names the file's time and counts.
- **A broken file:** when a command fails because `fill.json` or
  `reference.json` isn't valid JSON, show a banner on every page with the
  error and **Restore the newest backup**. Don't leave the person on an empty
  Fill page.

### Texts

Write for someone who has never seen a data folder. A button says what
happens; an error says what to do next. No "import/export" for the team
files: a person **opens** a file they got and **saves** or **creates** one to
send.

### Guide and README

- `docs/guide.md`: a new section **Work as a team**, with a part for the
  coordinator (build the reference, export it, create packages, optionally let
  Claude pre-decide, send both files, collect the export folders, load a
  decisions file to see a customer's final numbers) and a part for ops (open
  the reference file, open the package, review, export, send the folder; set a
  backup folder; restore after a failure). Numbered steps, as in the rest of
  the guide.
- A short **If something goes wrong** list: a broken file, a new PC, a wrong
  package. Each ends in the same three steps: reference file, package,
  decisions file.
- Root `README.md`: the three files under **Features**, the backups and the
  data folder on Windows (`%APPDATA%\dev.matchduck.app`) under **Storage**.

## Restore drill

Do this on the real data once tasks 8 to 10 are in, with two dev servers on
two empty data folders, A as the coordinator and B as an ops user:

1. A: import TOBIS and SHARC, add both reference sources, export the
   reference, run the fill for `TOBIS`, create the package.
1. B: open the reference file, open the package, decide ten review rows,
   reject two automatic fills, export.
1. Delete B's data folder. Start B again, open the reference file, the
   package, and the decisions file from B's export folder. Export again.
1. A: load B's decisions file with **the file wins**, export.

Put in your report: the `LoadReport` of steps 3 and 4, and the result of
`diff` on the three fill scripts without their header lines. They must be
equal. Run `npx vue-tsc --noEmit` and `npm run build`.

## Out of scope

Hiding pages from ops users: they see the whole app. A user name on
decisions. Building the matching matrix from the fill result.

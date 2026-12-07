# Task 7: Fill page, export, and README

Read [README.md](README.md) first. Tasks 4 and 6 are done before you start.
The commands are in [04-fill-in.md](04-fill-in.md) and
[05-export.md](05-export.md); check them against
`crates/matchduck-core/src/fill.rs`, and against `export.rs` once it exists.
Where the code differs from a brief, the code wins.

Task 5 runs at the same time in `crates/matchduck-core`. Code the export
against its brief, and test it once task 5 has finished. Stay in `src/` and
the root `README.md`.

## Goal

A **Fill** page that takes a person from a customer's imported dump to the
exported script: run the match, check how far to trust it, decide the
uncertain theaters, and export.

## What to build

- `src/types.ts`, `src/api.ts`, `src/store.ts`: the types and commands of
  tasks 4 and 5, `"fill"` in `Page`, `state.fill`.
- `src/views/FillView.vue`, a nav entry after **Reference**, and the
  breadcrumb and switch in `App.vue`.
- Reuse `components/TheaterSourceForm.vue` from task 6 for the customer's
  tables.

### The page

1. **Customer.** A select over the customers that have a run, and **Add
   customer**: a name and the theater table. Picking the table fills the
   `TheaterSource` form through `suggestTheaterSource`; the name defaults to
   the table's source prefix. **Run** calls `runFill`; **Run again** does the
   same for the selected customer, for use after a new dump or a changed
   reference. When the reference is empty, say so and link to the Reference
   page instead of offering **Run**.
1. **Result.** The counts as a row of figures: theaters, have a number,
   filled automatically, to review, no match, differ. Next to them, the
   self-check in one sentence: "Of 1,267 theaters that already have a number,
   the matcher would have set 640 correctly and 3 wrongly." When `wrong` isn't
   zero, link to the **Differ** tab, where those theaters are listed.
1. **Tabs** by status, each with its count: **Review**, **Automatic**,
   **Differ**, **No match**, **Have a number**. Each loads `fillRows` when
   opened. A text filter over name, town, and number, applied in the browser.
   When a tab holds `ROW_LIMIT` rows, say that the list is cut off.
   - **Review:** per theater, its name and address, the `reason`, and its
     candidates as rows: number, verdict in plain words (same cinema; same
     address, other name; same name, other address), the reference cinema's
     name and address, its source, and whether the reference disputes the
     number. **Accept** on a candidate, **No number** for the theater, and a
     field to type a number and accept it. When `numberInUse` is true, the
     accept button says which theater already has the number and asks once
     more. A decided theater shows its decision and **Undo**; it stays in the
     list until the next run, so the person can see what they did.
   - **Automatic:** theater, number, and the reference cinema it came from,
     with **Reject** per row.
   - **Differ:** theater, its number, and the `reason`. No actions: say on top
     that matchduck never changes an existing number and that these are for
     someone to check in the customer's database.
   - **No match** and **Have a number:** plain lists. On **No match**, the
     field to type a number.
1. **Export.** Under the result: how many theaters the script will fill
   (`toFill`), and how many are still open in the review. The target table,
   key column, and number column as three fields with the defaults
   `dbo.Theater`, `TheaterID`, `FFANr`, collapsed under "Target table".
   **Preview script** shows `previewFillScript` in a scrollable monospace box.
   **Export** asks for a folder and calls `exportFill`, then shows the three
   paths and the counts. Open review items don't block the export; the hint
   says they stay unchanged.

### Behaviour

- **Folder picker:** in Tauri, `open({ directory: true })` from
  `@tauri-apps/plugin-dialog`; `dialog:allow-open` is already granted in
  `src-tauri/capabilities/default.json`. In a browser, ask for a path with a
  prompt, as `pickFiles.ts` does. Put it next to `pickDataFiles`.
- `decideFill` returns the changed row and the customer's counts; update both
  in place without reloading the tab.
- Decisions are saved by the backend as they're made. There is no save button.
- A `problem` on the customer (its tables are missing) shows as a warning with
  the counts of the last run, and disables **Run again**.

### Look

As in task 6: existing classes, components, and tone, no new dependency. The
review is where a person spends their time, so make one theater with its
candidates readable at a glance: the customer's record and each candidate
aligned field by field, so a differing street or name stands out.

### README

Update the root `README.md`, in its existing style (present tense, second
person, bold for UI labels, short bullets), from the reports of tasks 1 to 6
and your own page:

- **Features:** SQL dumps in the import bullets; new bullets for
  **Reference** and **Fill**, including the rule that an existing number is
  never changed and how the exported script guards it.
- **Project layout:** the new crate and modules.
- **Storage:** `reference.json` and `fill.json`.
- A short section "Fill in a customer's FFA numbers" with the steps from
  import to running the script and the undo script.
- The intro sentence: matchduck no longer only queries CSV and Excel files.

## Verify

- `npx vue-tsc --noEmit` and `npm run build` pass.
- In browser mode with the real data: run the fill for `TOBIS`, accept one
  review candidate, reject one automatic fill, type a number for a theater
  without a match, undo one of them, and watch the counts follow. Export to a
  scratch folder and open the three files.
- Reload the page: the decisions are still there.
- Narrow and wide window; screenshots if you can take them.

## Out of scope

Any change in `crates/`. Describe a backend problem in your report instead of
working around it in the page.

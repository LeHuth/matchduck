# Task 6: Reference page

Read [README.md](README.md) first. Task 3 is done before you start; its
commands and types are in [03-ffa-reference.md](03-ffa-reference.md). Check
them against `crates/matchduck-core/src/reference.rs` and
`theater_source.rs`: where the code differs from the brief, the code wins.

Task 4 runs at the same time in `crates/matchduck-core`. Stay in `src/`.

## Goal

A **Reference** page where a person adds the sources of FFA numbers, sees how
many numbers the reference holds, and reads where the sources disagree.

## What to build

- `src/types.ts`: `TheaterSource`, `ReferenceSource`, `ReferenceOverview`,
  `ReferenceIssue`, `IssueSide`.
- `src/api.ts`: `suggestTheaterSource`, `referenceOverview`,
  `setReferenceSource`, `removeReferenceSource`, `rebuildReference`.
- `src/store.ts`: `"reference"` in `Page`, `state.reference`, and the actions,
  with errors going to `state.notice` like the matrix actions.
- `src/views/ReferenceView.vue`, a nav entry in `components/TableSidebar.vue`
  between **Query** and **Matrix**, and the breadcrumb and switch in
  `App.vue`.
- `src/components/TheaterSourceForm.vue`: the form that edits one
  `TheaterSource`. Task 7 reuses it for the customer's theaters, so keep it
  free of anything about the reference: it takes a table name, calls
  `suggestTheaterSource`, and emits the source.

### The page

1. **Sources.** One row per source: name, its tables, cinemas, how many have a
   number, distinct numbers, when it was loaded. A missing table is named as a
   warning ("the table … was deleted; the rows are from …"). Actions per
   source: **Reload** and **Remove**. Above the list: **Add source** and
   **Reload all**.
1. **Add source** (a `ModalDialog`): a name, and one or more tables. Picking a
   table calls `suggestTheaterSource` and fills the form:
   - For a VS dump, the three tables (`Theater`, `Adresse`, `Ort`), each a
     select over the existing tables.
   - For a flat table, a select per field over the table's columns: ID, name,
     FFA number, street, postal code, town. The last three can be "none".

   **Add another table** adds a second form to the same source; say in a hint
   that this is for exports that come as several sheets, such as SHARC's
   cinema and hall sheets. Editing a source opens the same dialog filled in.
1. **Numbers.** The four counts: total, confirmed by two sources, from one
   source, disputed. One sentence under them says what "disputed" means and
   that disputed numbers are never filled in automatically.
1. **Differences.** The issues, grouped by kind, each group with a count and a
   one-line explanation, collapsed when it has more than twenty rows. A row
   shows both sides next to each other (source, ID, name, street, town,
   number) and the `detail` sentence. Group titles in plain words:

   | Kind | Title |
   | --- | --- |
   | `numberDisputed` | Same number, different cinemas |
   | `cinemaDisputed` | Same cinema, different numbers |
   | `numberReused` | Number used twice in one source |
   | `unusualNumber` | Unusual numbers |
   | `invalidNumber` | Values that aren't numbers |

   A text filter over name, town, and number, applied in the browser.
1. **Empty state.** Before the first source: what the reference is for, and
   the two steps (import the SHARC export and the master data, add each as a
   source).

### Behaviour

- While a command runs, show the progress bar `App.vue` already has for
  imports and relation changes, and disable the buttons that would start
  another.
- After an import that replaces a table of a source, the reference is stale.
  Don't reload silently: show a hint on the page ("… was imported again after
  this source was loaded") when a table's import is newer than `loadedAt`, if
  you can tell from what the backend returns. If you can't, leave the hint out
  and say so in your report.
- **Remove** asks first, inside the page; the webview has no `confirm()`
  dialogs worth relying on. Look at how `MatrixView.vue` and `TableView.vue`
  confirm a removal and do the same.

### Look

Use what's there: the classes in `src/styles.css`, `ModalDialog.vue`,
`ResultGrid.vue` for wide tables, lucide icons, and the tone of the existing
views (short labels, a sentence of help where a term needs it). No new
dependency, no new colours or fonts. Read `MatrixView.vue` first; this page is
its closest relative.

## Verify

- `npx vue-tsc --noEmit` and `npm run build` pass.
- In browser mode (`npm run dev-server -- --data SCRATCH_FOLDER` and
  `npm run dev`, see the root README), with the real data imported: add
  `SHARC` with both sheets and `TOBIS` as a VS source, and compare the counts
  with the Data section of the README here. Remove and add a source again.
  Reload after importing a file again.
- Look at the page at a narrow and a wide window. If you can take screenshots
  with a headless browser, attach them to your report; if not, say so.

## Out of scope

The Fill page (task 7), editing reference rows, and any change in
`crates/`. If a command returns something the page can't use, describe it in
your report instead of changing the backend.

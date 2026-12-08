# Task 3: FFA reference

Read [README.md](README.md) first. Tasks 1 and 2 are done before you start:
`.sql` dumps import, and `crates/address-match` compares two places.

## Goal

One table with every FFA number we know, from any number of sources (SHARC,
TOBIS, later other customers), with the cinema it belongs to, and a list of
the places where the sources disagree.

## What to build

Two new modules in `crates/matchduck-core`: `theater_source.rs` and
`reference.rs`. Add `address-match` as a dependency.

### `theater_source.rs`: where a list of cinemas comes from

Task 4 uses this too, for the customer's theaters.

```rust
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TheaterSource {
    /// One table with a column per field; `None` fields are unknown.
    Flat { table: String, columns: FlatColumns },
    /// A VS dump: Theater.AdresseID → Adresse.OrtID → Ort.
    Vs { theater: String, address: String, city: String },
}
pub struct FlatColumns { id, name, ffa: String, street, postal_code, city: Option<String> }
```

- `select_sql(&self, catalog) -> Result<String>` gives a `SELECT` with the
  columns `id`, `name`, `street`, `postal_code`, `city`, `ffa`, all as trimmed
  text, one row per source row. It checks that the tables and columns exist
  and names the missing one in the error.
- For `Vs`: `Theater` LEFT JOIN `Adresse` on `AdresseID` LEFT JOIN `Ort` on
  `OrtID`; columns `TheaterID`, `Theater`, `Strasse`, `PLZ`, `Ort`, `FFANr`.
- `ffa_number(text) -> FfaValue`: `None` for empty, `-`, and `0`; `Number(u32)`
  for digits (also `1004.0`, in case a sheet column arrived as a number
  rendered with a fraction; check what the real workbook gives); `Invalid`
  for anything else. Use this one function everywhere a number is read.
- `suggest(catalog, table) -> TheaterSource`: when the table has `TheaterID`,
  `FFANr`, and `AdresseID`, and tables for `Adresse` and `Ort` exist, a `Vs`
  source. Find those two the way `relations.rs` finds a table by a
  `_`-separated part of its name, preferring the same source prefix.
  Otherwise a `Flat` source with the first column whose name fits: id
  `Kino ID`, `TheaterID`, `ID`; name `Kino Name`, `Theater`, `Name`; ffa
  `FFA ID`, `Kino FFA ID`, `FFANr`, `FFA`; street `Straße`, `Strasse`,
  `Street`; postal code `PLZ`, `Postleitzahl`, `Zip`; city `Stadt`, `Ort`,
  `City`. Compare names ignoring case, spaces, and underscores.

### `reference.rs`: the reference

**Source definitions** are stored in `reference.json` in the data folder:

```json
{ "sources": [ { "name": "SHARC", "tables": [ { "kind": "flat", … }, { "kind": "flat", … } ] },
               { "name": "TOBIS", "tables": [ { "kind": "vs", … } ] } ] }
```

A source can have several tables because SHARC comes as two sheets that each
hold cinemas the other lacks. Rows of one source with the same `id` and number
count once (the hall sheet has one row per hall).

**Tables**, rebuilt from the source tables, in one transaction:

- `matchduck_reference`: `source`, `source_table`, `source_id`,
  `ffa_nr INTEGER NOT NULL`, `name`, `street`, `postal_code`, `city`,
  `loaded_at`. One row per cinema of a source that has a valid number. The
  values are kept as the source wrote them, trimmed.
- `matchduck_reference_issues`: `kind`, `ffa_nr`, `source_a`, `id_a`,
  `source_b`, `id_b`, `detail`.
- A view `ffa_reference` for people who query with SQL or Beekeeper: one row
  per number with `ffa_nr`, `name`, `street`, `postal_code`, `city` (from the
  row that has a postal code, else from the first source in order),
  `sources` (comma-separated), and `status`.

The rows stay when a source table is deleted; the overview then says the
table is missing and the rows are from `loaded_at`.

**Issues.** Compare with `address_match::compare`:

| Kind | Meaning |
| --- | --- |
| `invalid_number` | A source row whose number isn't digits, `-`, or empty. The row isn't in the reference. |
| `unusual_number` | A number with a digit count other than 4 or 7. It stays in the reference. |
| `number_reused` | One source has the number on two cinemas that don't compare `Same`. |
| `number_disputed` | Two sources have the number on cinemas that compare `Different`. |
| `cinema_disputed` | Cinemas of two sources compare `Same` but have different numbers. |

For `cinema_disputed`, compare only pairs that share an
`address_match::PlaceKey::blocks` key, not every pair.

**Status of a number:**

- `disputed`: any `number_reused`, `number_disputed`, or `cinema_disputed`
  issue involves it.
- `confirmed`: at least two sources have it, and it isn't disputed.
- `single`: one source has it, and it isn't disputed.

Store the status so task 4 can read it without recomputing: a column on a
small table `matchduck_reference_numbers (ffa_nr, status)` that the view
joins.

### Commands

Add to `Session::handle`; types in camelCase.

| Command | Args | Result |
| --- | --- | --- |
| `suggestTheaterSource` | `{ table }` | `TheaterSource` |
| `referenceOverview` | none | `ReferenceOverview` |
| `setReferenceSource` | `{ source: ReferenceSource }` | `ReferenceOverview` |
| `removeReferenceSource` | `{ name }` | `ReferenceOverview` |
| `rebuildReference` | none | `ReferenceOverview` |

```ts
interface ReferenceSource { name: string; tables: TheaterSource[] }
interface ReferenceOverview {
  sources: {
    name: string; tables: TheaterSource[];
    cinemas: number; withNumber: number; distinctNumbers: number;
    loadedAt: string | null; missingTables: string[];
  }[];
  numbers: { total: number; confirmed: number; single: number; disputed: number };
  issues: ReferenceIssue[];
}
interface ReferenceIssue {
  kind: "invalidNumber" | "unusualNumber" | "numberReused" | "numberDisputed" | "cinemaDisputed";
  ffaNr: number | null; detail: string;
  a: IssueSide; b: IssueSide | null;
}
interface IssueSide { source: string; id: string; name: string; street: string; postalCode: string; city: string; ffa: string }
```

- `setReferenceSource` replaces a source of the same name (ignoring case),
  saves `reference.json` first, then rebuilds that source's rows and all
  issues and statuses. An empty name or no tables is an error.
- `referenceOverview` creates nothing: before the first source it returns
  empty lists (see `matrix::overview`).
- `rebuildReference` reloads every source whose tables exist, for use after
  importing a newer export.
- `detail` is a sentence a person can act on, such as "SHARC has 2641 for FT
  Thalia / Hollywood (Cineplex), Moritzstr. 6, Wiesbaden; TOBIS has it for
  Kino am Tegernsee, Karl-Theodor-Str. 63, Rottach-Egern".

## Tests

Inline tables in an in-memory database:

- `select_sql` for a `Vs` and a `Flat` source; a missing column is named.
- `suggest` finds the VS tables with a prefix and a date suffix in their names
  (`tobis_dbo_Theater_2026_12_07_123050`), and maps the SHARC sheet columns.
- `ffa_number` for `''`, `-`, `0`, ` 1004 `, `1004.0`, `12a`.
- Two sources: a number in both with the same address is `confirmed`; one in a
  single source is `single`; each issue kind appears with the right sides.
- A source with two tables counts a cinema once, and hall rows collapse.
- Setting a source again replaces its rows; removing it removes its rows and
  its issues.

## Check on the real data

How the real workbook arrives, measured after task 1: the tables are
`sharc_2026_12_03_FFA_SHARC_kino_ffanr` (1,164 rows) and
`sharc_2026_12_03_FFA_SHARC_saal_ffanr` (3,515 rows). `FFA ID` in the cinema
sheet is `VARCHAR` (`1004`, one `-`, and one invalid value `4-2-2`);
`Kino FFA ID` in the hall sheet is `INTEGER`. No value has a fraction. The
TOBIS tables are `tobis_dbo_Theater_2026_12_07_123050`, `…_Adresse_…`, and
`…_Ort_…`, with `FFANr` as `INTEGER`.

Import the files (README, end-to-end check), then set `SHARC` with both sheets
and `TOBIS` as a `Vs` source. Compare with the Data section: SHARC about 1,177
cinemas and 1,153 distinct numbers, TOBIS 1,267 rows and 1,264 distinct
numbers, 1,545 numbers in total.

Then measure the matcher, and put the numbers in your report: of the numbers
that both sources hold exactly once (860), how many pairs compare `Same`,
`SameAddress`, `SameName`, and `Different`? The prototype's street-only rule
called 621 the same address and 158 clearly different. Read twenty of the
`Different` pairs and twenty of the `cinemaDisputed` issues. If you see a
pattern that the normalization misses, fix it in `address-match` with a test,
and say so. Don't tune on single pairs.

## Out of scope

The UI (task 6), matching customer theaters (task 4), and editing or
correcting reference rows by hand.

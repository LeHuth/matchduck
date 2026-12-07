# Task 2: Name and address matching core

Read [README.md](README.md) first, above all the Data section.

## Goal

A small, pure Rust crate that answers one question: are these two records the
same cinema? Tasks 3 and 4 call it for every candidate pair. It has no
database and no I/O, so its tests run in a second.

## What to build

A new crate `crates/address-match`, added to `members` and
`[workspace.dependencies]` in the root `Cargo.toml`. It may depend on
`strsim` for edit distance and Jaro-Winkler; nothing else.

```rust
/// One cinema as a source gives it. Empty strings mean unknown.
pub struct Place<'a> { pub name: &'a str, pub street: &'a str, pub postal_code: &'a str, pub city: &'a str }

/// The normalized form, computed once per record.
pub struct PlaceKey { /* name tokens, street name, house number, postal code, city tokens */ }
impl PlaceKey {
    pub fn new(place: &Place) -> PlaceKey;
    /// Keys to group candidates by, so not every pair is compared: the postal
    /// code when known, and the first token of the city.
    pub fn blocks(&self) -> Vec<String>;
}

pub enum Verdict {
    /// Same cinema: address and name agree.
    Same,
    /// Same building, but the names don't agree: another cinema there, or a renamed one.
    SameAddress,
    /// Same town and name, but the address doesn't agree: moved, or a postal address.
    SameName,
    Different,
}

pub struct Comparison {
    pub verdict: Verdict,
    /// 0.0–1.0, for ranking candidates of one verdict.
    pub score: f64,
    pub street: f64,
    pub name: f64,
}

pub fn compare(a: &PlaceKey, b: &PlaceKey) -> Comparison;
```

Keep the thresholds as named constants at the top of the file.

### Start from the sharc-api matcher

sharc-api already matches cinemas by name and town, for uploaded trailer order
lists. Its pure core is three small classes in `/workspace/sharc-api/services`
with no database in them: `CinemaMatchScorer.php`, `CinemaMatchProfile.php`,
and `CinemaZipRules.php`. Read them and their tests
(`tests/unit/services/CinemaMatchScorerTest.php`,
`CinemaMatchProfileTest.php`) before you write anything. Don't change
sharc-api.

Port these parts to Rust, so both products judge a name the same way:

- **Folding:** lowercase, `ä`/`ö`/`ü` transliterated, the letters that don't
  decompose (`ß`, `ø`, `æ`, …), and accents stripped.
- **Token similarity:** exact 1.0; prefix 0.9 from three letters; one typo 0.9
  in words of five letters or more; two typos 0.8 in words of eight or more;
  else 0.
- **Name similarity:** coverage of one name's tokens by the other's, and the
  joined forms that catch glued and split words (`CinemaXX`/`Cinema XX`).
- **The German word lists** of `CinemaMatchProfile`: generic name words, weak
  city words (`bad`, `sankt`, `st`, `neu`), and city separators (`an der`,
  `am`, `a. d.`). Take the `de` pack as it is; the other languages aren't
  needed.
- **Postal regions:** two codes with the same first two digits are the same
  region (`CinemaZipRules::sameRegion`).
- **Its test cases** for names and cities, as Rust tests.

It was built for another job, so three things change:

- **Symmetric.** The scorer weights the list text over the SHARC name (0.7 to
  0.3), because a list row is short and a SHARC name long. Here two database
  records are compared and neither is the "input": use the coverage of the
  shorter name's tokens by the longer one's, so `compare(a, b)` equals
  `compare(b, a)`.
- **Names of only generic words.** The scorer gives `Kino` against `Kino Nord`
  a similarity of 0, because no token is left. TOBIS has many such names
  (`Cinema`, `Kinocenter`, `Filmtheater`). When one side has no distinctive
  token, compare all words instead.
- **City.** The scorer compares the first word after weak words, so
  `Schwäbisch Hall` equals `Schwäbisch Gmünd`. That's fine where a zip region
  and a person back it up; here it would let a wrong pair through to the
  street comparison. Use the stricter token-prefix rule below, with the
  scorer's separators and its typo tolerance per word.

And one thing is added: the scorer has no street, because trailer lists carry
none. Here the street and house number are what separates two cinemas of one
town, and the name is what separates two cinemas of one building.

The scorer's thresholds (`RESOLVE_THRESHOLD`, `RESOLVE_MARGIN`, …) are a first
calibration that runs in shadow mode in sharc-api and hasn't been measured
yet. Don't copy them as truth: the verdict rules below replace its weighted
confidence. Say in the crate's `//!` paragraph that the name and city logic
is ported from sharc-api's `CinemaMatchScorer`, so a later change there can be
carried over.

### Normalization

- **All fields:** lowercase; `ß` → `ss`; `ä`, `ö`, `ü` → `ae`, `oe`, `ue`;
  strip other accents (`é` → `e`); tabs and repeated whitespace collapse; trim.
  SHARC values carry leading spaces and tabs.
- **Street:** `straße`, `strasse`, `str.`, and `str` all become `str`, joined
  to the word before it, so `Hamburger Straße` equals `Hamburgerstr.`.
  Punctuation and spaces don't count. Split off the house number: the first
  number plus an optional letter. Handle `Hauptstr.67` (no space),
  `Süderstr. 22-24` and `Gutsmuthsstr. 27 - 28` (ranges compare by the first
  number), `13 a` and `13a`, a number in front (`7, avenue du Rock'n'Roll`),
  and no number (`An Der Alten Fahrt`). `<ohne>` is empty.
- **City:** cut at `/`, `(`, and `,`. Compare as tokens: equal, or one is a
  prefix of the other at a token boundary (`Prien` and `Prien am Chiemsee`,
  `Berlin` and `Berlin-Zehlendorf`, `Bad Neuenahr` and
  `Bad Neuenahr-Ahrweiler`, `Landau/Isar` and `Landau an der Isar`). `Ulm` and
  `Neu-Ulm` are different. `<ohne Ort>` is empty.
- **Postal code:** digits only. When both sides have one, equal codes count as
  the same town even if the city names differ. Different codes in the same
  region speak mildly against a match; codes in different regions rule it out
  (Frankfurt am Main and Frankfurt (Oder)). SHARC has none, so a missing code
  is neutral.
- **Name:** the scorer's tokens, with the changes above. Also drop tokens that
  are the city (`Cinema Ahlen` in Ahlen), and noise that the scorer's list
  lacks: `incl`, `inkl`, `oa`, `open`, `air`, `ev`, `ek`, and years. A token
  matches as a prefix too (`brazil` in `brazilkino`, `park` in `parktheater`),
  as in the scorer.

### Verdict

A starting point; tune it against the examples and say in your report what you
changed:

- **Town agrees** when the cities are compatible or the postal codes are
  equal. Without that the verdict is `Different`, whatever else agrees.
- **Address agrees** when the street names are near-equal (about 0.9
  Jaro-Winkler, to allow `Bernauer`/`Berauer`) and the house numbers are equal
  or one is missing. Different house numbers are tolerated only when the names
  are near-identical (`Das neue Capitol`, Im Herrengarten 8 and 1).
- **Name agrees** above a threshold of about 0.6 by the similarity above.
- Address and name agree → `Same`. Only the address → `SameAddress`. Only the
  name → `SameName`. Neither → `Different`.

## Tests

Each line is one pair, as `name | street | postal code | city`. These come
from the real data. Put them in table-driven tests.

`Same`:

| A | B |
| --- | --- |
| `Kinocenter Gernsbach \| Bleichstr.40 \| 76593 \| Gernsbach` | `Kinocenter Gernsbach \| Bleichstraße 40 \| \| Gernsbach` |
| `Luxor-Filmtheater \| Marstallstr. 23 \| \| Schwetzingen` | `Luxor Filmtheater Schwetzingen \| Marstallstraße 23 \| \| Schwetzingen` |
| `Cinema \| Alter Hof 11 \| \| Ahlen` | `Cinema Ahlen \| Alter Hof 11 \| \| Ahlen` |
| `Kur Lichtspiele \| Kirchstr.5 \| \| Bad Rothenfelde` | `Kur-Lichtspiele Bad Rothenfelde \| Kirchstraße 5  \| \| Bad Rothenfelde` |
| `Lichtblick \| Süderstr. 22-24 \| \| Heide/Holstein` | `Lichtblick \| Süderstraße 22-24 \| \| Heide` |
| `Kino Onikon Filminitiative e.V. \| Zweibrücker Hof 4 \| \| Herdecke` | `Kino Onikon - (Filminitiative e.v.) \| <tab>Zweibrücker Hof 4 \| \| Herdecke` |
| `Brazil \| Hirschgässle 7 a \| \| Schwäbisch-Gmünd` | `Brazilkino incl. OA \| Hirschgäßle 7  \| \| Schwäbisch Gmünd` |
| `Filmhaus \| Mainzer Str. 8 \| \| Saarbrücken` | `Filmhaus Saarbrücken \| Mainzer Straße 8 \| \| Saarbrücken` |
| `Mike's Kino \| Bernauer Str. 13 a \| \| Prien` | `Mikes Kino incl. Open Air \| Berauerstraße 13a \| \| Prien am Chiemsee` |
| `Bali \| Teltower Damm 33 \| \| Berlin` | `Bali Kino Berlin \| Teltower Damm 33 \| \| Berlin-Zehlendorf ` |
| `Kuki \| Marienplatz 6 \| \| Landau/Isar` | `KUKI Das Kultkino \| Marienplatz 6 \| \| Landau an der Isar` |
| `Kino-Center Rhein-Ahr \| Hauptstr.67 \| \| Bad Neuenahr` | `Kino-Center Rhein-Ahr e.K. (Scala) \| Hauptstraße 67 \| \| Bad Neuenahr-Ahrweiler` |
| `Der Tu-Film  \| Arcisstr. 21 \| \| München` | `der tu film - Filmclub an der Technischen Universität München e.V. \| Arcisstraße 21 \| \| München` |
| `Scala \| Klosterstr. 5 \| \| Warendorf` | `Scala-Studio Filmtheater \| Klosterstraße 5 \| \| Warendorf` |
| `Welttheater \| Backofenstr. 5 \| \| Einbeck` | `Welttheater-Einbeck  \| Backofenstr. 5 \| \| Einbeck` |
| `Linden-Theater \| Lindenstr. 16 \| \| Frechen` | `Linden-Theater / Frechen-Film e. V. \| Lindenstraße 16 \| \| Frechen` |
| `Cineplex \| Kressensteiner Str. 21 \| \| Kulmbach` | `Cineplex Kulmbach + OA Thurnau \| Kressenstein 21 \| \| Kulmbach` |
| `Das neue Capitol \| Im Herrengarten 8 \| \| Bad Berleburg` | ` Das neue Capitol  \| Im Herrengarten 1 \| \| Bad Berleburg` |

`SameAddress` (these must never come out as `Same`):

| A | B |
| --- | --- |
| `EM \| Bolzstr. 4 \| \| Stuttgart` | `Gloria \| <tab>Bolzstr. 4 \| \| Stuttgart` |
| `Cinema \| Königstr. 22 \| \| Stuttgart` | `Kino EM \| <tab>Königsstr. 22 \| \| Stuttgart` |
| `Cinema-Kinos \| Rossmarkt 7 \| \| Frankfurt` | `Eldorado \| Rossmarkt 7 \| \| Frankfurt am Main` |
| `Cineplex Titania \| Gutsmuthsstr. 27 - 28 \| \| Berlin` | `Cinema Bundesallee / Cinema am Walther-Schreiber-Platz \| Gutsmuthsstr. 27 - 28 \| \| Berlin` |
| `Kino am Olympiasee \| Arcisstr. 21 \| \| München` | `der tu film - Filmclub an der Technischen Universität München e.V. \| Arcisstraße 21 \| \| München` |
| `Kinostar Arthaus \| Kirchbrunnenstr. 3 \| \| Heilbronn` | `Universum (Kinostar) \| Kirchbrunnenstr. 3  \| \| Heilbronn` |
| `Cinemathek \| Bischofsgartenstr. 1 \| \| Köln` | `Filmforum im Museum Ludwig \| Bischofsgartenstr. 1 \| \| Köln` |
| `Gemeinde Kirchlengern \| Rathausplatz 1 \| \| Kirchlengern` | `Kommunales Kino Lichtblick Kirchlengern \| <tab>Rathausplatz 1 \| \| Kirchlengern` |

`SameName`:

| A | B |
| --- | --- |
| `Ring \| Spitalgraben 2 a \| \| Amberg` | `Ring Theater \| Hörmannstr.10 \| \| Amberg` |
| `Park \| Zwanziger Str. 3 \| \| Lindau` | `Parktheater inkl. Open Air 2024 \| Dreierstrasse 7-9 \| \| Lindau` |

`Different`:

| A | B |
| --- | --- |
| `Capitol \| Biegenstr. 8 \| 35037 \| Marburg` | `Studentischer Filmclub Marburg \| Deutschhausstr. 32 \| 35037 \| Marburg` |
| `UCI Kino Gera \| Reichsstr. 3 \| \| Gera` | `Kino im COMMA \| Heinrichstr. 47 \| \| Gera` |
| `Kino am Tegernsee \| Karl-Theodor-Str. 63 \| \| Rottach-Egern` | `FT Thalia / Hollywood (Cineplex) \| Moritzstr. 6 \| \| Wiesbaden` |
| `Obscura \| Schillerstr. 1 \| \| Ulm` | `Obscura - Filmkunst im Roxy \| Marlene-Dietrich-Str. 11 \| \| Neu-Ulm` |
| `Cineplex \| Hauptstr. 1 \| 10115 \| Berlin` | `Cineplex \| Hauptstr. 1 \| 80331 \| München` |

Also test the pieces on their own: street normalization and house-number
splitting for each form listed above, city compatibility including
`Ulm`/`Neu-Ulm`, `Frankfurt`/`Frankfurt am Main`, and
`Schwäbisch Hall`/`Schwäbisch Gmünd`, and that `compare` is symmetric.

Port the name and city cases of `CinemaMatchScorerTest.php` that still apply.
Three of them change on purpose; assert the new behaviour and say why in the
test name: `Kino` against `Kino Nord` no longer scores 0, `Metropol` against
`Metropol Zentrum` scores the same in both directions, and the city cases
follow the token-prefix rule.

If an example can't be met without breaking others, leave the test out and
name the pair in your report. Don't bend the rules around a single pair: the
`SameAddress` group is the one that must hold, because a wrong `Same` there
writes a wrong number into a customer database.

## Out of scope

Reading tables, deciding what to fill, and anything about FFA numbers. This
crate only compares two places.

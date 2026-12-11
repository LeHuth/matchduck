//! The facts that stand out in the details of a theater: what a person would otherwise find only
//! by comparing the raw rows of the theater and of the holders of its candidates' numbers. Each
//! fact is one sentence; the rows it comes from are in the details too.

use serde::Serialize;
use serde_json::Value;

use crate::fill::FillRow;
use crate::fill_details::{Field, NumberDetails, ReferenceCinema, SourceRows};

/// Columns whose equal value links a reference row to the theater's own record. TheaterID and
/// TheaterNr are left out: VS dumps number their theaters alike, so equal values there are chance.
const SHARED_IDENTIFIERS: [&str; 1] = ["EDINr"];
/// Words in a text column that hint at a closed, renamed, merged, or handed-over cinema.
const NOTE_WORDS: [&str; 9] =
    ["geschlossen", "closed", "betreiberwechsel", "umbenannt", "renamed", "vormals", "ehemals", "fusion", "merged"];
/// Words shown on each side of a note word.
const NOTE_CONTEXT_WORDS: usize = 8;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub kind: FactKind,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FactKind {
    /// A cinema's hall numbers start, or don't start, with its number.
    HallNumbers,
    /// A reference row has an identifier of the theater's own record.
    SharedIdentifier,
    /// A candidate's number is given to a cinema in another town.
    NumberElsewhere,
    /// A row is marked closed, dates an operator change, or a note hints at a change.
    SourceNote,
}

/// The facts, grouped by kind, from the theater's rows and those of the holders of the
/// candidates' numbers. The theater's own row in the reference, if its table is a source, is
/// left out: it says nothing new about the theater.
pub fn facts(theater: &SourceRows, row: &FillRow, numbers: &[NumberDetails]) -> Vec<Fact> {
    let holders: Vec<(u32, &ReferenceCinema)> = numbers
        .iter()
        .flat_map(|number| number.holders.iter().map(move |holder| (number.ffa_nr, holder)))
        .filter(|(_, holder)| !is_own_row(holder, theater, row))
        .collect();
    let mut facts = Vec::new();
    facts.extend(holders.iter().filter_map(|(number, holder)| hall_numbers(*number, holder)));
    facts.extend(holders.iter().flat_map(|(_, holder)| shared_identifiers(theater, holder)));
    facts.extend(holders.iter().filter_map(|(number, holder)| number_elsewhere(*number, holder, row)));
    facts.extend(source_notes("The theater", std::slice::from_ref(theater)));
    facts.extend(holders.iter().flat_map(|(_, holder)| source_notes(&label(holder), &holder.rows)));
    facts
}

fn is_own_row(holder: &ReferenceCinema, theater: &SourceRows, row: &FillRow) -> bool {
    let Some(own_table) = theater.table.as_deref() else {
        return false;
    };
    holder.cinema.id == row.theater_id
        && holder
            .rows
            .iter()
            .any(|rows| rows.table.as_deref().is_some_and(|table| table.eq_ignore_ascii_case(own_table)))
}

/// SHARC's hall sheet numbers a hall as the cinema's number and a two-digit index (1379 → 137901);
/// open-air halls have seven digits and are left out.
fn hall_numbers(number: u32, holder: &ReferenceCinema) -> Option<Fact> {
    if !(1000..10_000).contains(&number) {
        return None;
    }
    let mut halls: Vec<u64> = fields(&holder.rows)
        .filter(|field| is_hall_number_column(&field.column))
        .filter_map(|field| whole_number(&field.value))
        .filter(|hall| (100_000..1_000_000).contains(hall))
        .collect();
    halls.sort_unstable();
    halls.dedup();
    if halls.is_empty() {
        return None;
    }
    let foreign: Vec<u64> = halls.iter().copied().filter(|hall| hall / 100 != u64::from(number)).collect();
    let text = if foreign.is_empty() {
        let (noun, verb) = if halls.len() == 1 { ("hall number", "starts") } else { ("hall numbers", "start") };
        format!("{}: its {noun} {} {verb} with {number}.", label(holder), joined(&halls))
    } else {
        let (noun, verb) = if foreign.len() == 1 { ("hall number", "doesn't") } else { ("hall numbers", "don't") };
        format!(
            "{}: its {noun} {} {verb} start with {number}, so its number may come from another cinema.",
            label(holder),
            joined(&foreign)
        )
    };
    Some(Fact { kind: FactKind::HallNumbers, text })
}

fn is_hall_number_column(column: &str) -> bool {
    let column = column.to_lowercase();
    (column.contains("saal") || column.contains("hall")) && column.contains("ffa")
}

fn shared_identifiers(theater: &SourceRows, holder: &ReferenceCinema) -> Vec<Fact> {
    SHARED_IDENTIFIERS
        .iter()
        .filter_map(|column| {
            let own = identifier(std::slice::from_ref(theater), column)?;
            let theirs = identifier(&holder.rows, column)?;
            (own == theirs).then(|| Fact {
                kind: FactKind::SharedIdentifier,
                text: format!(
                    "{} has the theater's {column} {own}: the two records likely describe the same cinema.",
                    label(holder)
                ),
            })
        })
        .collect()
}

/// The first non-zero whole number in a column of that name.
fn identifier(rows: &[SourceRows], column: &str) -> Option<u64> {
    fields(rows)
        .filter(|field| field.column.eq_ignore_ascii_case(column))
        .filter_map(|field| whole_number(&field.value))
        .find(|value| *value != 0)
}

fn number_elsewhere(number: u32, holder: &ReferenceCinema, row: &FillRow) -> Option<Fact> {
    let cinema = &holder.cinema;
    if same_town(&cinema.postal_code, &cinema.city, &row.postal_code, &row.city) {
        return None;
    }
    Some(Fact {
        kind: FactKind::NumberElsewhere,
        text: format!(
            "{} gives {number} to {} in {}, not in {}.",
            cinema.source,
            cinema.name.trim(),
            town(&cinema.postal_code, &cinema.city),
            town(&row.postal_code, &row.city)
        ),
    })
}

/// A missing town counts as the same: it says nothing. One name inside the other counts too,
/// so that Frankfurt and Frankfurt am Main agree.
fn same_town(postal_code: &str, city: &str, other_postal_code: &str, other_city: &str) -> bool {
    if !postal_code.trim().is_empty() && postal_code.trim() == other_postal_code.trim() {
        return true;
    }
    let (city, other_city) = (city.trim().to_lowercase(), other_city.trim().to_lowercase());
    city.is_empty() || other_city.is_empty() || city.contains(&other_city) || other_city.contains(&city)
}

fn source_notes(label: &str, rows: &[SourceRows]) -> Vec<Fact> {
    let mut notes = Vec::new();
    for field in fields(rows) {
        let column = field.column.to_lowercase();
        let text = match &field.value {
            Value::Bool(true) if column.contains("geschlossen") || column.contains("closed") => {
                format!("{label} is marked closed ({}).", field.column)
            }
            Value::String(date) if column.contains("wechsel") => {
                format!("{label}: {} {}.", field.column, date.trim_end_matches(" 00:00:00"))
            }
            Value::String(written) => match note_excerpt(written) {
                Some(excerpt) => format!("{label}: {} says \"{excerpt}\"", field.column),
                None => continue,
            },
            _ => continue,
        };
        notes.push(Fact { kind: FactKind::SourceNote, text });
    }
    notes
}

/// The words around the first note word, or None when the text has none.
fn note_excerpt(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let hit = words.iter().position(|word| {
        let word = word.to_lowercase();
        NOTE_WORDS.iter().any(|note| word.contains(note))
    })?;
    let start = hit.saturating_sub(NOTE_CONTEXT_WORDS);
    let end = (hit + NOTE_CONTEXT_WORDS + 1).min(words.len());
    let mut excerpt = words[start..end].join(" ");
    if start > 0 {
        excerpt.insert_str(0, "… ");
    }
    if end < words.len() {
        excerpt.push_str(" …");
    }
    Some(excerpt)
}

fn fields(rows: &[SourceRows]) -> impl Iterator<Item = &Field> {
    rows.iter().flat_map(|rows| &rows.rows).flatten().flat_map(|part| &part.fields)
}

fn whole_number(value: &Value) -> Option<u64> {
    match value {
        Value::Number(number) => number.as_u64(),
        Value::String(written) => written.trim().parse().ok(),
        _ => None,
    }
}

fn label(holder: &ReferenceCinema) -> String {
    format!("{} {} ({})", holder.cinema.source, holder.cinema.id, holder.cinema.name.trim())
}

fn town(postal_code: &str, city: &str) -> String {
    [postal_code.trim(), city.trim()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

fn joined(numbers: &[u64]) -> String {
    numbers.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::fill::FillStatus;
    use crate::fill_details::RecordPart;
    use crate::reference::IssueSide;

    /// One row of one table, from column and value pairs.
    fn rows(table: &str, fields: &[(&str, Value)]) -> SourceRows {
        let fields =
            fields.iter().map(|(column, value)| Field { column: (*column).to_owned(), value: value.clone() }).collect();
        SourceRows {
            table: Some(table.to_owned()),
            total: 1,
            rows: vec![vec![RecordPart { table: table.to_owned(), fields }]],
            problem: None,
        }
    }

    fn holder(source: &str, id: &str, name: &str, city: &str, number: u32, rows: Vec<SourceRows>) -> ReferenceCinema {
        ReferenceCinema {
            cinema: IssueSide {
                source: source.to_owned(),
                id: id.to_owned(),
                name: name.to_owned(),
                street: String::new(),
                postal_code: String::new(),
                city: city.to_owned(),
                ffa: number.to_string(),
            },
            rows,
        }
    }

    fn number(ffa_nr: u32, holders: Vec<ReferenceCinema>) -> NumberDetails {
        NumberDetails { ffa_nr, status: Some("disputed".to_owned()), holders, issues: Vec::new() }
    }

    fn theater_row() -> FillRow {
        FillRow {
            theater_id: "939".to_owned(),
            name: "Capitol".to_owned(),
            street: "Im Herrengarten 8".to_owned(),
            postal_code: "57319".to_owned(),
            city: "Bad Berleburg".to_owned(),
            current_ffa: None,
            status: FillStatus::Review,
            reason: None,
            proposed_ffa: None,
            number_in_use: false,
            number_holders: Vec::new(),
            decision: None,
            assessment: None,
            candidates: Vec::new(),
            reference_holders: Vec::new(),
        }
    }

    fn texts(facts: &[Fact], kind: FactKind) -> Vec<&str> {
        facts.iter().filter(|fact| fact.kind == kind).map(|fact| fact.text.as_str()).collect()
    }

    #[test]
    fn hall_numbers_that_start_with_the_cinemas_number_and_those_that_dont() {
        let theater = rows("kd_Theater", &[("TheaterID", json!(939))]);
        let numbers = [
            number(
                1379,
                vec![holder("SHARC", "1243", " Das neue Capitol ", "Bad Berleburg", 1379, vec![
                    rows("kino", &[("Kino ID", json!(1243)), ("FFA ID", json!("1379"))]),
                    rows("saal", &[("Kino FFA ID", json!(1379)), ("Saal FFA ID", json!(137901))]),
                ])],
            ),
            number(
                1234,
                vec![holder("SHARC", "492", "Novum", "Büdingen", 1234, vec![
                    rows("saal", &[("Saal FFA ID", json!(427001))]),
                    rows("saal", &[("Saal FFA ID", json!("178401"))]),
                    rows("saal", &[("Saal FFA ID", json!(1002704))]),
                ])],
            ),
        ];

        let facts = facts(&theater, &theater_row(), &numbers);

        assert_eq!(
            texts(&facts, FactKind::HallNumbers),
            [
                "SHARC 1243 (Das neue Capitol): its hall number 137901 starts with 1379.",
                "SHARC 492 (Novum): its hall numbers 178401, 427001 don't start with 1234, so its number may come \
                 from another cinema.",
            ]
        );
    }

    #[test]
    fn a_shared_edi_number_links_records_but_an_equal_theater_id_alone_does_not() {
        let theater =
            rows("kd_Theater", &[("TheaterID", json!(939)), ("EDINr", json!(9563)), ("TheaterNr", json!(20939))]);
        let numbers = [
            number(
                1379,
                vec![holder("FILMAGENTIN", "939", "Das neue Capitol", "Bad Berleburg", 1379, vec![rows(
                    "fa_Theater",
                    &[("TheaterID", json!(939)), ("EDINr", json!(9563))],
                )])],
            ),
            number(
                4206,
                vec![holder("TOBIS", "92", "Das neue Capitol", "Bad Berleburg", 4206, vec![rows(
                    "vs_Theater",
                    &[("TheaterID", json!(939)), ("EDINr", json!(1439)), ("TheaterNr", json!(20939))],
                )])],
            ),
        ];

        let facts = facts(&theater, &theater_row(), &numbers);

        assert_eq!(
            texts(&facts, FactKind::SharedIdentifier),
            ["FILMAGENTIN 939 (Das neue Capitol) has the theater's EDINr 9563: the two records likely describe the \
              same cinema."]
        );
    }

    #[test]
    fn the_theaters_own_row_in_the_reference_is_left_out() {
        let theater = rows("kd_Theater", &[("EDINr", json!(9563)), ("Notiz", json!("Seit 2020 geschlossen"))]);
        let own = holder("KD", "939", "Capitol", "Bad Berleburg", 1379, vec![rows(
            "KD_THEATER",
            &[("EDINr", json!(9563)), ("Notiz", json!("Seit 2020 geschlossen"))],
        )]);

        let facts = facts(&theater, &theater_row(), &[number(1379, vec![own])]);

        assert_eq!(facts, [Fact {
            kind: FactKind::SourceNote,
            text: "The theater: Notiz says \"Seit 2020 geschlossen\"".to_owned()
        }]);
    }

    #[test]
    fn a_number_given_to_a_cinema_in_another_town() {
        let theater = rows("kd_Theater", &[]);
        let mut gauting = holder("FILMAGENTIN", "7093", "Filmforum im Bosco", "Gauting", 4206, Vec::new());
        gauting.cinema.postal_code = "82131".to_owned();
        let numbers = [number(4206, vec![
            holder("TOBIS", "92", "Das neue Capitol", "bad berleburg", 4206, Vec::new()),
            holder("SHARC", "1", "Ohne Ort", "", 4206, Vec::new()),
            gauting,
        ])];

        let facts = facts(&theater, &theater_row(), &numbers);

        assert_eq!(
            texts(&facts, FactKind::NumberElsewhere),
            ["FILMAGENTIN gives 4206 to Filmforum im Bosco in 82131 Gauting, not in 57319 Bad Berleburg."]
        );
    }

    #[test]
    fn closed_flags_operator_changes_and_notes_that_hint_at_a_change() {
        let theater = rows("kd_Theater", &[("Geschlossen", json!(false)), ("Notiz", json!("Digital."))]);
        let note = "KEINE Reklame, DCPs an: EJOT Holding GmbH & Co. KG, c/o Das neue Capitol, Im Herrengarten 1, 57319 \
                    Bad Berleburg und Neu ab 01.12.2023: TL Kai Winterhoff, Betreiberwechsel u. P.K.Dispo (vormals \
                    Capitol, Bernd Wormelsdorf)";
        let numbers = [number(1379, vec![holder("FILMAGENTIN", "939", "Das neue Capitol", "Bad Berleburg", 1379, vec![
            rows("fa_Theater", &[
                ("Notiz", json!(note)),
                ("Geschlossen", json!(true)),
                ("Betreiberwechseldatum", json!("2023-12-01 00:00:00")),
            ]),
        ])])];

        let facts = facts(&theater, &theater_row(), &numbers);

        assert_eq!(texts(&facts, FactKind::SourceNote), [
            "FILMAGENTIN 939 (Das neue Capitol): Notiz says \"… Berleburg und Neu ab 01.12.2023: TL Kai Winterhoff, \
             Betreiberwechsel u. P.K.Dispo (vormals Capitol, Bernd Wormelsdorf)\"",
            "FILMAGENTIN 939 (Das neue Capitol) is marked closed (Geschlossen).",
            "FILMAGENTIN 939 (Das neue Capitol): Betreiberwechseldatum 2023-12-01.",
        ]);
    }
}

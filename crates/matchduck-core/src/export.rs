//! The export: the files a person runs against the customer's MSSQL database. A T-SQL
//! script sets the numbers of `matchduck_fill_result`, an undo script resets them, and a
//! `;`-separated report says per theater what happened, and a fourth file lists the conflicts
//! of `matchduck_fill_conflicts`; a fifth file is the customer's decisions file. Every
//! `UPDATE` of the fill script changes a row only while its number is 0 or NULL, so it holds
//! even if the customer's database changed after the dump.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{NaiveDateTime, Utc};
use duckdb::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::catalog::quote_identifier;
use crate::decisions_file;
use crate::error::{Error, Result};
use crate::file_import::sanitize_name;
use crate::fill::{
    self, Assessment, AssessmentVerdict, CONFLICT_COLUMNS, CONFLICTS_VIEW, DecidedBy, Decision, FillCandidate, FillRow,
    FillStatus, FillStore, RESULT_VIEW, RUNS_TABLE,
};
use crate::reference::{IssueSide, describe};

const BOM: &str = "\u{feff}";
const CRLF: &str = "\r\n";
const REPORT_COLUMNS: [&str; 20] = [
    "theater_id", "name", "street", "postal_code", "city", "ffa_before", "ffa_after", "result", "reason",
    "reference_source", "reference_id", "reference_name", "reference_street", "reference_city", "score",
    "decided_by", "confirmed", "note", "assessment", "assessment_note",
];

/// The customer's table; `table` is `schema.table` or `table`. Blank fields take the default.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExportTarget {
    pub table: String,
    pub id_column: String,
    pub ffa_column: String,
}

impl Default for ExportTarget {
    fn default() -> ExportTarget {
        ExportTarget {
            table: "dbo.Theater".to_owned(),
            id_column: "TheaterID".to_owned(),
            ffa_column: "FFANr".to_owned(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub script: PathBuf,
    pub undo_script: PathBuf,
    pub report: PathBuf,
    /// The rows of `matchduck_fill_conflicts` for the customer; only a header when there are none.
    pub conflicts: PathBuf,
    /// The customer's decisions file, as [`decisions_file::save`] writes it.
    pub decisions: PathBuf,
    /// All fills, the assistant's unconfirmed ones included.
    pub filled: u64,
    /// Fills the assistant accepted and no person confirmed.
    pub filled_assistant: u64,
    pub differs: u64,
    pub review_open: u64,
    pub rejected: u64,
    pub no_match: u64,
    pub closed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Kept,
    FilledAuto,
    FilledManual,
    /// Accepted by the assistant and not confirmed by a person.
    FilledAssistant,
    Differs,
    ReviewOpen,
    Rejected,
    NoMatch,
    Closed,
}

impl Outcome {
    fn as_str(self) -> &'static str {
        match self {
            Outcome::Kept => "kept",
            Outcome::FilledAuto => "filled_auto",
            Outcome::FilledManual => "filled_manual",
            Outcome::FilledAssistant => "filled_assistant",
            Outcome::Differs => "differs",
            Outcome::ReviewOpen => "review_open",
            Outcome::Rejected => "rejected",
            Outcome::NoMatch => "no_match",
            Outcome::Closed => "closed",
        }
    }
}

struct Theater {
    row: FillRow,
    outcome: Outcome,
    /// The number the script writes; only for the filled outcomes.
    written: Option<u32>,
    /// The candidate the report and the comment name.
    reference: Option<usize>,
}

/// The customer's last run, as the export reads it.
struct Run {
    customer: String,
    table: String,
    ran_at: String,
    theaters: Vec<Theater>,
    /// The theaters that had each number when the run read the customer's table.
    holders: HashMap<u32, Vec<String>>,
    /// The customer's rows of `matchduck_fill_conflicts`, in [`CONFLICT_COLUMNS`] order.
    conflicts: Vec<Vec<String>>,
}

/// One `UPDATE` of the fill script.
struct Fill<'a> {
    theater: &'a Theater,
    id: i64,
    number: u32,
    /// Set for an accepted number that other theaters hold: their IDs, which the guard allows.
    allowed_holders: Option<Vec<i64>>,
}

/// The target's names, bracket-quoted for T-SQL.
struct Names {
    table: String,
    id: String,
    ffa: String,
    ffa_plain: String,
}

struct Files {
    stem: String,
    script: String,
    undo: String,
    report: String,
    conflicts: String,
}

/// The text `export` writes to the fill script, without the byte-order mark.
pub fn preview(connection: &Connection, store: &FillStore, customer: &str, target: &ExportTarget) -> Result<String> {
    let run = read_run(connection, store, customer)?;
    fill_script(&run, &names(target)?, Utc::now().naive_utc())
}

/// Writes the fill script, the undo script, the report, the conflicts, and the decisions file into
/// `directory`, replacing files of the same name.
pub fn export(
    connection: &Connection,
    store: &FillStore,
    customer: &str,
    directory: &Path,
    target: &ExportTarget,
) -> Result<ExportResult> {
    if !directory.is_dir() {
        return Err(Error::Match(format!(
            "The folder {} doesn't exist. Choose an existing folder for the export.",
            directory.display()
        )));
    }
    let run = read_run(connection, store, customer)?;
    let now = Utc::now();
    let files = files(&run, &names(target)?, now.naive_utc())?;
    let path = |suffix: &str| directory.join(format!("{}{suffix}", files.stem));
    let result = ExportResult {
        script: path(".sql"),
        undo_script: path("_undo.sql"),
        report: path("_report.csv"),
        conflicts: path("_conflicts.csv"),
        decisions: path("_decisions.json"),
        filled: count(&run, Outcome::FilledAuto)
            + count(&run, Outcome::FilledManual)
            + count(&run, Outcome::FilledAssistant),
        filled_assistant: count(&run, Outcome::FilledAssistant),
        differs: count(&run, Outcome::Differs),
        review_open: count(&run, Outcome::ReviewOpen),
        rejected: count(&run, Outcome::Rejected),
        no_match: count(&run, Outcome::NoMatch),
        closed: count(&run, Outcome::Closed),
    };
    for (path, text) in [
        (&result.script, &files.script),
        (&result.undo_script, &files.undo),
        (&result.report, &files.report),
        (&result.conflicts, &files.conflicts),
    ] {
        fs::write(path, format!("{BOM}{text}")).map_err(Error::io(format!("writing {}", path.display())))?;
    }
    let index = store.position(customer).ok_or_else(|| fill::no_customer(customer))?;
    decisions_file::save(connection, &store.customers[index], &result.decisions, now)?;
    Ok(result)
}

fn files(run: &Run, names: &Names, now: NaiveDateTime) -> Result<Files> {
    let customer = sanitize_name(&run.customer);
    if customer.is_empty() {
        return Err(Error::Match(format!(
            "The customer name {:?} gives no file name. Give the customer a name with letters or digits.",
            run.customer
        )));
    }
    let stem = format!("{customer}_ffa_fill_{}", now.format("%Y-%m-%d"));
    Ok(Files {
        script: fill_script(run, names, now)?,
        undo: undo_script(run, names, now, &stem)?,
        report: report(run),
        conflicts: conflicts_csv(run),
        stem,
    })
}

fn read_run(connection: &Connection, store: &FillStore, customer: &str) -> Result<Run> {
    let index = store.position(customer).ok_or_else(|| fill::no_customer(customer))?;
    let name = store.customers[index].name.clone();
    let no_run = || Error::Match(format!("There is no fill run for {name}. Run the fill, then export."));
    if !fill::tables_exist(connection)? {
        return Err(no_run());
    }
    let mut statement = connection.prepare(&format!(
        "SELECT source_table, strftime(ran_at, '%Y-%m-%d %H:%M') FROM {RUNS_TABLE} WHERE lower(customer) = lower(?)"
    ))?;
    let found = statement
        .query_map(params![name], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?
        .next()
        .transpose()?;
    let Some((table, ran_at)) = found else {
        return Err(no_run());
    };

    let mut statement = connection.prepare(&format!(
        "SELECT theater_id, ffa_nr, origin FROM {RESULT_VIEW} WHERE lower(customer) = lower(?)"
    ))?;
    let mut result: HashMap<String, (i64, String)> = HashMap::new();
    for row in statement.query_map(params![name], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))? {
        let (theater_id, number, origin): (String, i64, String) = row?;
        result.insert(theater_id, (number, origin));
    }

    let rows = fill::rows(connection, &name, None, i64::MAX as usize)?;
    let mut holders: HashMap<u32, Vec<String>> = HashMap::new();
    for row in &rows {
        if let Some(number) = row.current_ffa {
            holders.entry(number).or_default().push(row.theater_id.clone());
        }
    }
    let theaters = rows
        .into_iter()
        .map(|row| {
            let found = result.get(&row.theater_id);
            let outcome = outcome(&row, found.map(|(_, origin)| origin.as_str()));
            let written = match outcome {
                Outcome::FilledAuto | Outcome::FilledManual | Outcome::FilledAssistant => {
                    found.and_then(|(number, _)| u32::try_from(*number).ok())
                }
                _ => None,
            };
            let reference = reference(&row, outcome, written);
            Theater { row, outcome, written, reference }
        })
        .collect();
    let columns: Vec<String> = CONFLICT_COLUMNS
        .iter()
        .map(|column| match *column {
            "assessment_confirmed" => {
                "CASE WHEN assessment_confirmed THEN 'yes' WHEN NOT assessment_confirmed THEN 'no' END".to_owned()
            }
            column => format!("CAST({} AS VARCHAR)", quote_identifier(column)),
        })
        .collect();
    let mut statement = connection.prepare(&format!(
        "SELECT {} FROM {CONFLICTS_VIEW} WHERE lower(customer) = lower(?) \
         ORDER BY TRY_CAST(theater_id AS BIGINT) NULLS LAST, theater_id",
        columns.join(", ")
    ))?;
    let conflicts = statement
        .query_map(params![name], |row| {
            (0..CONFLICT_COLUMNS.len())
                .map(|index| -> duckdb::Result<String> { Ok(row.get::<_, Option<String>>(index)?.unwrap_or_default()) })
                .collect::<duckdb::Result<Vec<String>>>()
        })?
        .collect::<duckdb::Result<Vec<_>>>()?;
    Ok(Run { customer: name, table, ran_at, theaters, holders, conflicts })
}

/// A theater with a number is never filled, whatever the result view says.
fn outcome(row: &FillRow, origin: Option<&str>) -> Outcome {
    match row.status {
        FillStatus::Closed => return Outcome::Closed,
        FillStatus::HasNumber => return Outcome::Kept,
        FillStatus::Differs => return Outcome::Differs,
        _ if row.current_ffa.is_some() => return Outcome::Kept,
        _ => {}
    }
    match (origin, row.decision.as_ref().map(|decided| &decided.decision)) {
        (Some("manual"), _) => Outcome::FilledManual,
        (Some("assistant"), _) => Outcome::FilledAssistant,
        (Some(_), _) => Outcome::FilledAuto,
        (None, Some(Decision::Reject)) => Outcome::Rejected,
        (None, _) if row.status == FillStatus::None => Outcome::NoMatch,
        (None, _) => Outcome::ReviewOpen,
    }
}

/// The candidate with the number in question; for a difference, the one with another number.
fn reference(row: &FillRow, outcome: Outcome, written: Option<u32>) -> Option<usize> {
    let with = |number: Option<u32>| {
        number.and_then(|number| row.candidates.iter().position(|candidate| candidate.ffa_nr == number))
    };
    match outcome {
        Outcome::FilledAuto | Outcome::FilledManual | Outcome::FilledAssistant => with(written),
        Outcome::ReviewOpen => with(suggested(row).or(row.proposed_ffa)),
        Outcome::Rejected => with(row.proposed_ffa),
        Outcome::Kept => with(row.current_ffa),
        Outcome::Differs => row
            .candidates
            .iter()
            .position(|candidate| Some(candidate.ffa_nr) != row.current_ffa),
        Outcome::NoMatch | Outcome::Closed => None,
    }
}

fn count(run: &Run, outcome: Outcome) -> u64 {
    run.theaters.iter().filter(|theater| theater.outcome == outcome).count() as u64
}

fn names(target: &ExportTarget) -> Result<Names> {
    let defaults = ExportTarget::default();
    let pick = |value: &str, default: &str| {
        let value = value.trim();
        if value.is_empty() { default.to_owned() } else { value.to_owned() }
    };
    let table = pick(&target.table, &defaults.table);
    let ffa_plain = pick(&target.ffa_column, &defaults.ffa_column);
    let quoted_table = match table.split_once('.') {
        Some((schema, name)) if !schema.trim().is_empty() && !name.trim().is_empty() => {
            format!("{}.{}", bracket(schema.trim()), bracket(name.trim()))
        }
        Some(_) => {
            return Err(Error::Match(format!(
                "{table} isn't a table name. Give it as schema.table, such as dbo.Theater, or as table."
            )));
        }
        None => bracket(&table),
    };
    Ok(Names {
        table: quoted_table,
        id: bracket(&pick(&target.id_column, &defaults.id_column)),
        ffa: bracket(&ffa_plain),
        ffa_plain,
    })
}

fn bracket(name: &str) -> String {
    format!("[{}]", name.replace(']', "]]"))
}

/// The `UPDATE`s in theater order. IDs and numbers become integer literals, so a text ID
/// that isn't a whole number stops the export.
fn fills(run: &Run) -> Result<Vec<Fill<'_>>> {
    run.theaters
        .iter()
        .filter_map(|theater| theater.written.map(|number| (theater, number)))
        .map(|(theater, number)| {
            let id = whole_number(&theater.row.theater_id).ok_or_else(|| {
                Error::Match(format!(
                    "Theater ID {} of {} isn't a whole number, and the script names theaters only by whole \
                     numbers. Check the ID column of the customer's table.",
                    theater.row.theater_id, run.customer
                ))
            })?;
            // Only a confirmed decision narrows the guard; the assistant's own accept keeps the full one.
            let allowed_holders = match theater.outcome {
                Outcome::FilledManual => run.holders.get(&number).and_then(|holders| {
                    holders.iter().map(|holder| whole_number(holder)).collect::<Option<Vec<i64>>>()
                }),
                _ => None,
            };
            Ok(Fill { theater, id, number, allowed_holders })
        })
        .collect()
}

fn whole_number(text: &str) -> Option<i64> {
    let text = text.trim();
    (!text.is_empty() && text.bytes().enumerate().all(|(index, byte)| byte.is_ascii_digit() || index == 0 && byte == b'-'))
        .then(|| text.parse().ok())
        .flatten()
}

fn fill_script(run: &Run, names: &Names, now: NaiveDateTime) -> Result<String> {
    let fills = fills(run)?;
    let auto = count(run, Outcome::FilledAuto);
    let manual = count(run, Outcome::FilledManual);
    let assistant = count(run, Outcome::FilledAssistant);
    let by_assistant = if assistant > 0 {
        format!(
            ", {} accepted by the assistant and not yet confirmed by a person",
            thousands(assistant)
        )
    } else {
        String::new()
    };
    let mut lines = vec![
        comment(&format!(
            "matchduck: FFA numbers for {}, written {} UTC",
            run.customer,
            now.format("%Y-%m-%d %H:%M")
        )),
        table_line(run),
        comment(&format!(
            "Sets {} on {} theaters that have none: {} matched automatically, {} accepted in the review{by_assistant}.",
            names.ffa_plain,
            thousands(fills.len() as u64),
            thousands(auto),
            thousands(manual)
        )),
        comment(&format!(
            "Not changed: {} theaters that have a number, {} that differ from the reference (listed at the end),",
            thousands(count(run, Outcome::Kept)),
            thousands(count(run, Outcome::Differs))
        )),
        comment(&format!(
            "{} open in the review, {} rejected, {} without a match.",
            thousands(count(run, Outcome::ReviewOpen)),
            thousands(count(run, Outcome::Rejected)),
            thousands(count(run, Outcome::NoMatch))
        )),
        comment(&format!("No statement changes a row whose {} is not 0.", names.ffa_plain)),
    ];
    let closed = count(run, Outcome::Closed);
    if closed > 0 {
        lines.insert(
            lines.len() - 1,
            comment(&format!("Left alone as closed: {} theaters.", thousands(closed))),
        );
    }
    lines.extend(frame_start("filled"));
    if fills.is_empty() {
        lines.push(comment("Nothing to fill."));
    }
    let mut first_with: HashMap<u32, i64> = HashMap::new();
    for fill in &fills {
        let (table, id, ffa, number) = (&names.table, &names.id, &names.ffa, fill.number);
        lines.push(String::new());
        lines.push(fill_comment(fill));
        if let Some(holders) = &fill.allowed_holders {
            lines.push(comment(&format!(
                "{} {number} as well. A person accepted that duplicate knowingly, so the guard allows it \
                 and stops only a further one.",
                theaters_have(holders)
            )));
        }
        if let Some(first) = first_with.get(&number) {
            lines.push(comment(&format!(
                "Theater {first} above gets {number} as well; the guard skips this UPDATE if that one ran."
            )));
        }
        first_with.entry(number).or_insert(fill.id);
        let except = match &fill.allowed_holders {
            Some(holders) => format!(
                " AND {id} NOT IN ({})",
                holders.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")
            ),
            None => String::new(),
        };
        lines.push(format!("UPDATE {table} SET {ffa} = {number}"));
        lines.push(format!(" WHERE {id} = {} AND ({ffa} = 0 OR {ffa} IS NULL)", fill.id));
        lines.push(format!("   AND NOT EXISTS (SELECT 1 FROM {table} WHERE {ffa} = {number}{except});"));
        lines.push("IF @@ROWCOUNT = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;".to_owned());
    }
    lines.extend(frame_end("filled", fills.len()));
    lines.push(String::new());
    let differences: Vec<&Theater> = run
        .theaters
        .iter()
        .filter(|theater| theater.outcome == Outcome::Differs)
        .collect();
    if differences.is_empty() {
        lines.push(comment("Differences between this database and the reference: none."));
    } else {
        lines.push(comment("Differences between this database and the reference. Nothing was changed."));
        for theater in differences {
            let row = &theater.row;
            let assessment = row.assessment.as_ref().map_or(String::new(), |assessment| {
                format!(
                    " Assessment ({}): {}.{}",
                    assessed_by(assessment),
                    assessment.verdict.plain(),
                    note_after(assessment.note.as_deref())
                )
            });
            lines.push(comment(&format!(
                "{} {}: {}{assessment}",
                row.theater_id,
                describe(&theater_side(row)),
                row.reason.as_deref().unwrap_or("differs from the reference")
            )));
        }
    }
    Ok(join(&lines))
}

fn undo_script(run: &Run, names: &Names, now: NaiveDateTime, stem: &str) -> Result<String> {
    let fills = fills(run)?;
    let mut lines = vec![
        comment(&format!(
            "matchduck: undoes {stem}.sql for {}, written {} UTC",
            run.customer,
            now.format("%Y-%m-%d %H:%M")
        )),
        table_line(run),
        comment(&format!(
            "Sets {} back to 0 on the {} theaters that script fills, on each only while it still holds the \
             number the script wrote.",
            names.ffa_plain,
            thousands(fills.len() as u64)
        )),
    ];
    lines.extend(frame_start("reset"));
    if fills.is_empty() {
        lines.push(comment("Nothing to undo."));
    }
    for fill in &fills {
        lines.push(String::new());
        lines.push(fill_comment(fill));
        lines.push(format!(
            "UPDATE {} SET {ffa} = 0 WHERE {} = {} AND {ffa} = {};",
            names.table,
            names.id,
            fill.id,
            fill.number,
            ffa = names.ffa
        ));
        lines.push("IF @@ROWCOUNT = 1 SET @reset = @reset + 1 ELSE SET @skipped = @skipped + 1;".to_owned());
    }
    lines.extend(frame_end("reset", fills.len()));
    Ok(join(&lines))
}

/// No `GO` and no `+=`, so the variables span the script and old SQL Server versions run it.
fn frame_start(counter: &str) -> Vec<String> {
    [
        "SET XACT_ABORT ON;".to_owned(),
        "SET NOCOUNT ON;".to_owned(),
        "BEGIN TRANSACTION;".to_owned(),
        format!("DECLARE @{counter} int, @skipped int;"),
        format!("SET @{counter} = 0;"),
        "SET @skipped = 0;".to_owned(),
    ]
    .into()
}

fn frame_end(counter: &str, expected: usize) -> Vec<String> {
    vec![
        String::new(),
        format!("SELECT @{counter} AS {counter}, @skipped AS skipped, {expected} AS expected;"),
        "COMMIT TRANSACTION;".to_owned(),
    ]
}

fn table_line(run: &Run) -> String {
    comment(&format!(
        "Theater table of the dump: {} ({} theaters), fill run of {} UTC",
        run.table,
        thousands(run.theaters.len() as u64),
        run.ran_at
    ))
}

fn fill_comment(fill: &Fill) -> String {
    let theater = fill.theater;
    let source = match theater.reference.map(|index| &theater.row.candidates[index]) {
        Some(candidate) => format!(
            "{} {}: {} ({})",
            candidate.source,
            candidate.id,
            describe(&candidate_side(candidate)),
            how_filled(theater)
        ),
        None if theater.outcome == Outcome::FilledManual && !by_assistant(theater) => {
            format!("{} (typed in during the review)", fill.number)
        }
        None => format!("{} ({})", fill.number, how_filled(theater)),
    };
    comment(&format!(
        "{} {}  <-  {source}",
        theater.row.theater_id,
        describe(&theater_side(&theater.row))
    ))
}

/// How a filled number was decided, for its comment line; the note stays on that line.
fn how_filled(theater: &Theater) -> String {
    let note = theater.row.decision.as_ref().and_then(|decided| decided.note.as_deref());
    match theater.outcome {
        Outcome::FilledAuto => "auto".to_owned(),
        Outcome::FilledAssistant => match note {
            Some(note) => format!("accepted by the assistant: {note}"),
            None => "accepted by the assistant".to_owned(),
        },
        _ if by_assistant(theater) => "accepted by the assistant, confirmed".to_owned(),
        _ => "accepted in the review".to_owned(),
    }
}

/// The number the assistant suggests for a theater in the review, if any.
fn suggested(row: &FillRow) -> Option<u32> {
    match row.decision.as_ref().map(|decided| &decided.decision) {
        Some(Decision::Suggest { ffa_nr }) => Some(*ffa_nr),
        _ => None,
    }
}

fn by_assistant(theater: &Theater) -> bool {
    theater.row.decision.as_ref().is_some_and(|decided| decided.by == DecidedBy::Assistant)
}

fn assessed_by(assessment: &Assessment) -> &'static str {
    match (assessment.by, assessment.confirmed) {
        (DecidedBy::Person, _) => "person",
        (DecidedBy::Assistant, true) => "assistant, confirmed",
        (DecidedBy::Assistant, false) => "assistant",
    }
}

fn note_after(note: Option<&str>) -> String {
    note.map_or(String::new(), |note| format!(" {note}"))
}

fn theaters_have(ids: &[i64]) -> String {
    match ids {
        [id] => format!("Theater {id} has"),
        ids => format!(
            "Theaters {} have",
            ids.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")
        ),
    }
}

fn report(run: &Run) -> String {
    let mut lines = vec![REPORT_COLUMNS.join(";")];
    for theater in &run.theaters {
        let row = &theater.row;
        let number = |value: Option<u32>| value.map_or(String::new(), |number| number.to_string());
        let after = match theater.outcome {
            Outcome::FilledAuto | Outcome::FilledManual | Outcome::FilledAssistant => theater.written,
            _ => row.current_ffa,
        };
        let assistant = by_assistant(theater);
        let reason = match theater.outcome {
            Outcome::FilledAssistant => {
                joined("Accepted by the assistant, not confirmed by a person.", row.reason.as_deref())
            }
            Outcome::FilledManual if assistant => {
                joined("Accepted by the assistant, confirmed by a person.", row.reason.as_deref())
            }
            Outcome::FilledManual => joined("Accepted in the review.", row.reason.as_deref()),
            Outcome::Rejected if assistant => joined("Rejected by the assistant.", row.reason.as_deref()),
            Outcome::Rejected => joined("Rejected in the review.", row.reason.as_deref()),
            Outcome::ReviewOpen => match suggested(row) {
                Some(ffa_nr) => joined(
                    &format!("The assistant suggests {ffa_nr}; a person decides."),
                    row.reason.as_deref(),
                ),
                None => row.reason.clone().unwrap_or_default(),
            },
            _ => row.reason.clone().unwrap_or_default(),
        };
        let decided = row.decision.as_ref();
        let assessment = row.assessment.as_ref();
        let candidate = theater.reference.map(|index| &row.candidates[index]);
        let field = |pick: fn(&FillCandidate) -> String| candidate.map(pick).unwrap_or_default();
        let fields = [
            row.theater_id.clone(),
            row.name.clone(),
            row.street.clone(),
            row.postal_code.clone(),
            row.city.clone(),
            number(row.current_ffa),
            number(after),
            theater.outcome.as_str().to_owned(),
            reason,
            field(|candidate| candidate.source.clone()),
            field(|candidate| candidate.id.clone()),
            field(|candidate| candidate.name.clone()),
            field(|candidate| candidate.street.clone()),
            field(|candidate| candidate.city.clone()),
            // A decimal comma: the `;` delimiter is for an Excel with German settings.
            field(|candidate| format!("{:.2}", candidate.score).replace('.', ",")),
            decided.map_or(String::new(), |decided| decided.by.as_str().to_owned()),
            decided.map_or(String::new(), |decided| (if decided.confirmed { "yes" } else { "no" }).to_owned()),
            decided.and_then(|decided| decided.note.clone()).unwrap_or_default(),
            assessment.map_or(String::new(), |assessment| {
                format!("{} ({})", verdict_name(assessment.verdict), assessed_by(assessment))
            }),
            assessment.and_then(|assessment| assessment.note.clone()).unwrap_or_default(),
        ];
        lines.push(fields.iter().map(|value| csv_field(value)).collect::<Vec<_>>().join(";"));
    }
    join(&lines)
}

fn conflicts_csv(run: &Run) -> String {
    let mut lines = vec![CONFLICT_COLUMNS.join(";")];
    for row in &run.conflicts {
        lines.push(row.iter().map(|value| csv_field(value)).collect::<Vec<_>>().join(";"));
    }
    join(&lines)
}

fn verdict_name(verdict: AssessmentVerdict) -> &'static str {
    match verdict {
        AssessmentVerdict::TheaterRight => "theater_right",
        AssessmentVerdict::ReferenceRight => "reference_right",
        AssessmentVerdict::Unclear => "unclear",
    }
}

fn joined(first: &str, then: Option<&str>) -> String {
    match then {
        Some(then) => format!("{first} {then}"),
        None => first.to_owned(),
    }
}

fn csv_field(text: &str) -> String {
    if text.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// A single-line `--` comment: line breaks and other control characters become spaces.
fn comment(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_control() || c == '\u{2028}' || c == '\u{2029}' { ' ' } else { c })
        .collect();
    format!("-- {text}")
}

fn theater_side(row: &FillRow) -> IssueSide {
    IssueSide {
        id: row.theater_id.clone(),
        name: row.name.clone(),
        street: row.street.clone(),
        postal_code: row.postal_code.clone(),
        city: row.city.clone(),
        ..IssueSide::default()
    }
}

fn candidate_side(candidate: &FillCandidate) -> IssueSide {
    IssueSide {
        id: candidate.id.clone(),
        name: candidate.name.clone(),
        street: candidate.street.clone(),
        postal_code: candidate.postal_code.clone(),
        city: candidate.city.clone(),
        ..IssueSide::default()
    }
}

fn thousands(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

fn join(lines: &[String]) -> String {
    let mut text = lines.join(CRLF);
    text.push_str(CRLF);
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    use crate::fill::tests::{database, tobis_source};
    use crate::theater_source::{FlatColumns, TheaterSource};
    use crate::fill::{
        AssessmentChange, Decided, DecisionChange, FillDefinition, assess, assistant_assess, assistant_decide, confirm,
        decide, mirror_decisions, run,
    };

    fn at() -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap().and_hms_opt(16, 40, 0).unwrap()
    }

    fn store() -> FillStore {
        let mut store = FillStore::default();
        store.set("TOBIS", tobis_source()).unwrap();
        store
    }

    /// Runs the fill for TOBIS, then applies the decisions.
    fn decided(connection: &Connection, decisions: Vec<(&str, DecisionChange)>) -> FillStore {
        let mut store = store();
        run(connection, &store.customers[0]).unwrap();
        for (theater_id, change) in decisions {
            let definition = decide(connection, &mut store, "TOBIS", theater_id, change).unwrap();
            mirror_decisions(connection, &definition).unwrap();
        }
        store
    }

    fn built(connection: &Connection, store: &FillStore, target: &ExportTarget) -> Files {
        let run = read_run(connection, store, "tobis").unwrap();
        files(&run, &names(target).unwrap(), at()).unwrap()
    }

    /// The `UPDATE` statements, comment lines left out first, so a `;` in a name can't split one.
    fn statements(script: &str) -> Vec<String> {
        let code: Vec<&str> = script.lines().filter(|line| !line.starts_with("--")).collect();
        code.join(" ")
            .split(';')
            .map(|statement| statement.trim().to_owned())
            .filter(|statement| statement.starts_with("UPDATE"))
            .collect()
    }

    fn updated_ids(script: &str) -> Vec<String> {
        statements(script)
            .iter()
            .map(|statement| {
                let (_, rest) = statement.split_once("WHERE [TheaterID] = ").unwrap();
                rest.split_whitespace().next().unwrap().to_owned()
            })
            .collect()
    }

    #[test]
    fn the_fill_script_of_a_small_case_reads_as_expected() {
        let connection = database();
        let store = decided(
            &connection,
            vec![("102", DecisionChange::Reject), ("107", DecisionChange::Accept { ffa_nr: 6001 })],
        );

        let files = built(&connection, &store, &ExportTarget::default());

        assert_eq!(files.stem, "TOBIS_ffa_fill_2026-12-08");
        let ran_at = read_run(&connection, &store, "TOBIS").unwrap().ran_at;
        let expected = "\
-- matchduck: FFA numbers for TOBIS, written 2026-12-08 16:40 UTC
-- Theater table of the dump: tobis_Theater (15 theaters), fill run of RAN_AT UTC
-- Sets FFANr on 2 theaters that have none: 1 matched automatically, 1 accepted in the review.
-- Not changed: 2 theaters that have a number, 2 that differ from the reference (listed at the end),
-- 6 open in the review, 1 rejected, 2 without a match.
-- No statement changes a row whose FFANr is not 0.
SET XACT_ABORT ON;
SET NOCOUNT ON;
BEGIN TRANSACTION;
DECLARE @filled int, @skipped int;
SET @filled = 0;
SET @skipped = 0;

-- 101 Scala-Studio Filmtheater, Klosterstraße 5, 48231 Warendorf  <-  SHARC 1: Scala, Klosterstr. 5, Warendorf (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1004
 WHERE [TheaterID] = 101 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1004);
IF @@ROWCOUNT = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 107 Capitol, Biegenstr. 8, 35037 Marburg  <-  SHARC 9: Capitol, Biegenstr. 8, Marburg (accepted in the review)
-- Theater 108 has 6001 as well. A person accepted that duplicate knowingly, so the guard allows it and stops only a further one.
UPDATE [dbo].[Theater] SET [FFANr] = 6001
 WHERE [TheaterID] = 107 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 6001 AND [TheaterID] NOT IN (108));
IF @@ROWCOUNT = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

SELECT @filled AS filled, @skipped AS skipped, 2 AS expected;
COMMIT TRANSACTION;

-- Differences between this database and the reference. Nothing was changed.
-- 108 Cineplex, Deutschhausstr. 32, 35037 Marburg: The customer has 6001, but the reference has it only for other cinemas: SHARC has it for Capitol, Biegenstr. 8, Marburg.
-- 113 Linden-Theater, Lindenstraße 16, 50226 Frechen: SHARC has 1513 for Linden-Theater, Lindenstr. 16, Frechen, which looks like the same cinema; the customer has 15130.
"
        .replace("RAN_AT", &ran_at)
        .replace('\n', "\r\n");
        assert_eq!(files.script, expected);
        assert_eq!(
            preview(&connection, &store, "tobis", &ExportTarget::default())
                .unwrap()
                .lines()
                .skip(1)
                .collect::<Vec<_>>(),
            expected.lines().skip(1).collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_assistants_fills_and_assessments_are_marked_in_the_script_and_the_report() {
        let connection = database();
        let mut store = decided(&connection, vec![]);
        let note = "Same building, the candidate is\nthe operator's name -- it's the same hall.";
        for (theater_id, ffa_nr, note) in [("103", 2002, note), ("104", 4001, "Moved across the street.")] {
            let definition =
                assistant_decide(&connection, &mut store, "TOBIS", theater_id, DecisionChange::Accept { ffa_nr }, note).unwrap();
            mirror_decisions(&connection, &definition).unwrap();
        }
        let ids = vec!["104".to_owned()];
        confirm(&mut store, "TOBIS", Some(ids.as_slice())).unwrap();
        let verdict = Some(fill::AssessmentVerdict::ReferenceRight);
        assistant_assess(&connection, &mut store, "TOBIS", "113", verdict, "Typing slip: one digit too many.").unwrap();
        let change = AssessmentChange { verdict: fill::AssessmentVerdict::TheaterRight, note: None };
        let definition = assess(&connection, &mut store, "TOBIS", "108", Some(change)).unwrap();
        mirror_decisions(&connection, &definition).unwrap();

        let files = built(&connection, &store, &ExportTarget::default());

        let script = &files.script;
        assert!(script.contains(
            "-- Sets FFANr on 4 theaters that have none: 2 matched automatically, 1 accepted in the review, 1 accepted \
             by the assistant and not yet confirmed by a person.\r\n"
        ));
        let line = |prefix: &str| script.split("\r\n").find(|line| line.starts_with(prefix)).unwrap().to_owned();
        assert!(
            line("-- 103 ").ends_with("(accepted by the assistant: Same building, the candidate is the operator's name -- it's the same hall.)"),
            "{}",
            line("-- 103 ")
        );
        assert!(line("-- 104 ").ends_with("(accepted by the assistant, confirmed)"), "{}", line("-- 104 "));
        assert!(!script.replace("\r\n", "").contains(['\r', '\n']));
        let update = statements(script).into_iter().find(|statement| statement.contains("[TheaterID] = 103")).unwrap();
        assert!(update.ends_with("AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2002)"), "{update}");
        assert!(update.contains("AND ([FFANr] = 0 OR [FFANr] IS NULL)"));
        assert!(line("-- 108 ").ends_with(" Assessment (person): the customer's number looks right."), "{}", line("-- 108 "));
        assert!(
            line("-- 113 ").ends_with(" Assessment (assistant): the reference looks right. Typing slip: one digit too many."),
            "{}",
            line("-- 113 ")
        );

        let report: Vec<&str> = files.report.trim_end().split("\r\n").collect();
        let row = |id: &str| *report.iter().find(|line| line.starts_with(&format!("{id};"))).unwrap();
        assert!(row("103").contains(";2002;filled_assistant;Accepted by the assistant, not confirmed by a person. "), "{}", row("103"));
        assert!(
            row("103").ends_with(";assistant;no;Same building, the candidate is the operator's name -- it's the same hall.;;"),
            "{}",
            row("103")
        );
        assert!(row("104").contains(";4001;filled_manual;\"Accepted by the assistant, confirmed by a person. "), "{}", row("104"));
        assert!(row("104").ends_with(";assistant;yes;Moved across the street.;;"), "{}", row("104"));
        assert!(row("113").ends_with(";;;;reference_right (assistant);Typing slip: one digit too many."), "{}", row("113"));
        assert!(row("108").ends_with(";;;;theater_right (person);"), "{}", row("108"));
        let run = read_run(&connection, &store, "TOBIS").unwrap();
        assert_eq!((count(&run, Outcome::FilledAssistant), count(&run, Outcome::FilledManual)), (1, 1));
    }

    #[test]
    fn a_theater_with_a_number_never_gets_an_update_even_with_a_forced_decision() {
        let connection = database();
        let mut store = store();
        run(&connection, &store.customers[0]).unwrap();
        let decisions = &mut store.customers[0].decisions;
        decisions.insert("112".into(), Decided::by_person(Decision::Accept { ffa_nr: 1234 }));
        decisions.insert("113".into(), Decided::by_person(Decision::Accept { ffa_nr: 1513 }));
        mirror_decisions(&connection, &store.customers[0]).unwrap();
        connection
            .execute_batch("INSERT INTO matchduck_fill_decisions VALUES ('TOBIS', '114', 'accept', 4321, 'person', NULL, true, NULL)")
            .unwrap();

        let files = built(&connection, &store, &ExportTarget::default());

        assert_eq!(updated_ids(&files.script), ["101", "102"]);
        assert!(!files.script.contains("1234") && !files.script.contains("4321"));
    }

    #[test]
    fn every_update_of_a_larger_case_carries_the_guard_and_no_number_goes_to_two_theaters() {
        let connection = Connection::open_in_memory().unwrap();
        let names = ["Capitol", "Gloria", "Apollo", "Union", "Metropol", "Schauburg", "Odeon", "Corso", "Rex", "Atlantis"];
        let towns = ["Ulm", "Kiel", "Bonn", "Heide", "Marburg", "Amberg", "Frechen", "Celle", "Hof", "Fulda"];
        let mut sharc = Vec::new();
        let (mut theaters, mut addresses, mut places) = (Vec::new(), Vec::new(), Vec::new());
        for (town_index, town) in towns.iter().enumerate() {
            places.push(format!("({town_index}, '{town}')"));
            for (name_index, name) in names.iter().enumerate() {
                let i = town_index * names.len() + name_index;
                let number = 2000 + i;
                sharc.push(format!("({i}, '{name}', 'Hauptstraße {i}', '{town}', '{number}')"));
                addresses.push(format!("({i}, 'Hauptstr. {i}', '', {town_index})"));
                let ffa = if i % 3 == 0 { number } else { 0 };
                theaters.push(format!("({}, '{name}', {i}, {ffa})", 500 + i));
            }
        }
        connection
            .execute_batch(&format!(
                "CREATE TABLE sharc_kino (\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, \"Straße\" VARCHAR, Stadt VARCHAR, \
                     \"FFA ID\" VARCHAR); INSERT INTO sharc_kino VALUES {}; \
                 CREATE TABLE tobis_Theater (TheaterID INTEGER, Theater VARCHAR, AdresseID INTEGER, FFANr INTEGER); \
                 INSERT INTO tobis_Theater VALUES {}; \
                 CREATE TABLE tobis_Adresse (AdresseID INTEGER, Strasse VARCHAR, PLZ VARCHAR, OrtID INTEGER); \
                 INSERT INTO tobis_Adresse VALUES {}; \
                 CREATE TABLE tobis_Ort (OrtID INTEGER, Ort VARCHAR); INSERT INTO tobis_Ort VALUES {};",
                sharc.join(", "),
                theaters.join(", "),
                addresses.join(", "),
                places.join(", ")
            ))
            .unwrap();
        let mut references = crate::reference::ReferenceStore::default();
        references
            .set(crate::reference::ReferenceSource {
                name: "SHARC".into(),
                tables: vec![crate::theater_source::TheaterSource::Flat {
                    table: "sharc_kino".into(),
                    columns: crate::theater_source::FlatColumns {
                        id: "Kino ID".into(),
                        name: "Kino Name".into(),
                        ffa: "FFA ID".into(),
                        street: Some("Straße".into()),
                        postal_code: None,
                        city: Some("Stadt".into()),
                    },
                }],
            })
            .unwrap();
        crate::reference::load(&connection, &references, None).unwrap();
        let store = decided(
            &connection,
            vec![("501", DecisionChange::Reject), ("502", DecisionChange::Accept { ffa_nr: 2000 })],
        );

        let files = built(&connection, &store, &ExportTarget::default());

        let updates = statements(&files.script);
        assert!(updates.len() > 50, "{}", updates.len());
        for statement in &updates {
            assert!(statement.contains("AND ([FFANr] = 0 OR [FFANr] IS NULL)"), "{statement}");
            assert!(statement.contains("NOT EXISTS"), "{statement}");
        }
        let ids = updated_ids(&files.script);
        assert!(ids.iter().all(|id| (id.parse::<usize>().unwrap() - 500) % 3 != 0), "{ids:?}");
        assert!(!ids.contains(&"501".to_owned()));
        assert!(files.script.contains("Theater 500 has 2000 as well."));
        let mut numbers: Vec<&str> = updates
            .iter()
            .map(|statement| statement.split("SET [FFANr] = ").nth(1).unwrap().split_whitespace().next().unwrap())
            .collect();
        numbers.sort();
        let count = numbers.len();
        numbers.dedup();
        assert_eq!(numbers.len(), count);
    }

    #[test]
    fn a_name_with_a_line_break_a_quote_and_dashes_stays_in_its_comment() {
        let connection = database();
        connection
            .execute_batch(
                "UPDATE tobis_Theater SET Theater = 'Open' || chr(13) || chr(10) || 'DROP TABLE x; -- it''s' \
                 WHERE TheaterID = 115",
            )
            .unwrap();
        let store = decided(&connection, vec![("115", DecisionChange::Accept { ffa_nr: 9999 })]);

        let files = built(&connection, &store, &ExportTarget::default());

        let line = files
            .script
            .split("\r\n")
            .find(|line| line.contains("DROP"))
            .unwrap();
        assert_eq!(
            line,
            "-- 115 Open  DROP TABLE x; -- it's, Holtenauer Str. 162, 24105 Kiel  <-  9999 (typed in during the review)"
        );
        assert!(!files.script.replace("\r\n", "").contains(['\r', '\n']));
        assert_eq!(files.script.matches("DROP").count(), 1);
        assert_eq!(files.undo.matches("DROP").count(), 1);
        assert!(files.undo.split("\r\n").filter(|line| line.contains("DROP")).all(|line| line.starts_with("-- ")));
    }

    #[test]
    fn the_files_start_with_a_byte_order_mark_and_use_crlf() {
        let connection = database();
        let store = decided(&connection, vec![]);
        let directory = std::env::temp_dir().join(format!("matchduck-export-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();

        let result = export(&connection, &store, "tobis", &directory, &ExportTarget::default()).unwrap();

        for path in [&result.script, &result.undo_script, &result.report, &result.conflicts] {
            let bytes = fs::read(path).unwrap();
            assert_eq!(&bytes[..3], [0xEF, 0xBB, 0xBF], "{}", path.display());
            let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
            assert!(text.ends_with("\r\n"));
            assert_eq!(text.matches('\n').count(), text.matches("\r\n").count(), "{}", path.display());
        }
        let name = |path: &PathBuf| path.file_name().unwrap().to_string_lossy().into_owned();
        let date = Utc::now().format("%Y-%m-%d").to_string();
        assert_eq!(
            [name(&result.script), name(&result.undo_script), name(&result.report), name(&result.conflicts)],
            [
                format!("TOBIS_ffa_fill_{date}.sql"),
                format!("TOBIS_ffa_fill_{date}_undo.sql"),
                format!("TOBIS_ffa_fill_{date}_report.csv"),
                format!("TOBIS_ffa_fill_{date}_conflicts.csv"),
            ]
        );
        assert_eq!(
            (result.filled, result.differs, result.review_open, result.rejected, result.no_match),
            (2, 2, 7, 0, 2)
        );
        let again = export(&connection, &store, "tobis", &directory, &ExportTarget::default()).unwrap();
        assert_eq!(again.script, result.script);
        fs::remove_dir_all(&directory).ok();
    }

    #[test]
    fn the_target_table_is_bracket_quoted_with_and_without_a_schema() {
        let target = |table: &str, id: &str| ExportTarget { table: table.into(), id_column: id.into(), ffa_column: " ".into() };
        let quoted = |table: &str, id: &str| {
            let names = names(&target(table, id)).unwrap();
            format!("{} {} {}", names.table, names.id, names.ffa)
        };

        assert_eq!(quoted("dbo.Theater", "TheaterID"), "[dbo].[Theater] [TheaterID] [FFANr]");
        assert_eq!(quoted("Theater", ""), "[Theater] [TheaterID] [FFANr]");
        assert_eq!(quoted("kunde.dbo.The]ater", "ID]"), "[kunde].[dbo.The]]ater] [ID]]] [FFANr]");
        assert_eq!(
            names(&target(".Theater", "")).err().unwrap().to_string(),
            ".Theater isn't a table name. Give it as schema.table, such as dbo.Theater, or as table."
        );
        let connection = database();
        let store = decided(&connection, vec![]);
        let files = built(&connection, &store, &target("Kino]", "Kino ID"));
        assert!(files.script.contains(
            "UPDATE [Kino]]] SET [FFANr] = 1004\r\n WHERE [Kino ID] = 101 AND ([FFANr] = 0 OR [FFANr] IS NULL)\r\n   \
             AND NOT EXISTS (SELECT 1 FROM [Kino]]] WHERE [FFANr] = 1004);"
        ));
    }

    #[test]
    fn the_undo_script_resets_each_fill_only_while_it_holds_the_written_number() {
        let connection = database();
        let store = decided(&connection, vec![("103", DecisionChange::Accept { ffa_nr: 2002 })]);

        let files = built(&connection, &store, &ExportTarget::default());

        let undo: Vec<&str> = files.undo.split("\r\n").filter(|line| line.starts_with("UPDATE")).collect();
        assert_eq!(
            undo,
            [
                "UPDATE [dbo].[Theater] SET [FFANr] = 0 WHERE [TheaterID] = 101 AND [FFANr] = 1004;",
                "UPDATE [dbo].[Theater] SET [FFANr] = 0 WHERE [TheaterID] = 102 AND [FFANr] = 2001;",
                "UPDATE [dbo].[Theater] SET [FFANr] = 0 WHERE [TheaterID] = 103 AND [FFANr] = 2002;",
            ]
        );
        assert!(files.undo.starts_with("-- matchduck: undoes TOBIS_ffa_fill_2026-12-08.sql for TOBIS"));
        assert!(files.undo.contains("SELECT @reset AS reset, @skipped AS skipped, 3 AS expected;\r\nCOMMIT TRANSACTION;"));
    }

    #[test]
    fn the_report_has_one_row_per_theater_and_quotes_a_name_with_a_semicolon() {
        let connection = database();
        connection
            .execute_batch("UPDATE tobis_Theater SET Theater = 'Open; Air \"Süd\"' WHERE TheaterID = 111")
            .unwrap();
        let store = decided(
            &connection,
            vec![("102", DecisionChange::Reject), ("104", DecisionChange::Accept { ffa_nr: 4001 })],
        );

        let files = built(&connection, &store, &ExportTarget::default());

        let lines: Vec<&str> = files.report.trim_end().split("\r\n").collect();
        assert_eq!(lines.len(), 16);
        assert_eq!(lines[0], REPORT_COLUMNS.join(";"));
        let row = |id: &str| *lines.iter().find(|line| line.starts_with(&format!("{id};"))).unwrap();
        assert_eq!(row("101"), "101;Scala-Studio Filmtheater;Klosterstraße 5;48231;Warendorf;;1004;filled_auto;;SHARC;1;Scala;Klosterstr. 5;Warendorf;1,00;;;;;");
        assert!(row("102").starts_with("102;EM;Bolzstr. 4;70173;Stuttgart;;;rejected;Rejected in the review.;SHARC;2;EM;"), "{}", row("102"));
        assert_eq!(
            row("104"),
            "104;Ring Theater;Hörmannstr. 10;92224;Amberg;;4001;filled_manual;\"Accepted in the review. SHARC has 4001 for \
             Ring, Spitalgraben 2, Amberg; only the name agrees, the address doesn't. Check whether the theater \
             moved.\";SHARC;4;Ring;Spitalgraben 2;Amberg;0,60;person;yes;;;"
        );
        assert_eq!(row("111"), "111;\"Open; Air \"\"Süd\"\"\";<ohne>;;<ohne Ort>;;;no_match;;;;;;;;;;;;");
        assert!(row("112").starts_with("112;Kinocenter Gernsbach;Bleichstraße 40;76593;Gernsbach;8001;8001;kept;;SHARC;11;"), "{}", row("112"));
        assert_eq!(
            row("113"),
            "113;Linden-Theater;Lindenstraße 16;50226;Frechen;15130;15130;differs;\"SHARC has 1513 for Linden-Theater, \
             Lindenstr. 16, Frechen, which looks like the same cinema; the customer has 15130.\";SHARC;12;Linden-Theater;\
             Lindenstr. 16;Frechen;1,00;;;;;"
        );
        assert!(row("105").starts_with("105;Capitol;Marktstr. 1;89073;Ulm;;;review_open;\"Several cinemas match: "), "{}", row("105"));
    }

    #[test]
    fn without_fills_the_script_has_no_update_and_still_lists_the_differences() {
        let connection = database();
        let store = decided(&connection, vec![("101", DecisionChange::Reject), ("102", DecisionChange::Reject)]);

        let files = built(&connection, &store, &ExportTarget::default());

        assert!(statements(&files.script).is_empty());
        assert!(!files.script.contains("UPDATE ["));
        assert!(files.script.contains("-- Sets FFANr on 0 theaters that have none: 0 matched automatically, 0 accepted"));
        assert!(files.script.contains("-- Nothing to fill.\r\n\r\nSELECT @filled AS filled, @skipped AS skipped, 0 AS expected;"));
        assert!(files.script.contains("-- 113 Linden-Theater, Lindenstraße 16, 50226 Frechen: SHARC has 1513"));
        assert!(!files.undo.contains("UPDATE ["));
    }

    #[test]
    fn the_export_needs_a_run_an_existing_folder_and_whole_number_ids() {
        let connection = database();
        let store = store();
        let missing = std::env::temp_dir().join("matchduck-export-missing-folder");
        let errors = [
            preview(&connection, &store, "tobis", &ExportTarget::default()).unwrap_err(),
            preview(&connection, &FillStore::default(), "Kunde", &ExportTarget::default()).unwrap_err(),
            export(&connection, &store, "tobis", &missing, &ExportTarget::default()).unwrap_err(),
        ]
        .map(|error| error.to_string());
        assert_eq!(
            errors,
            [
                "There is no fill run for TOBIS. Run the fill, then export.".to_owned(),
                "There is no fill for Kunde. Run the fill for it first.".to_owned(),
                format!(
                    "The folder {} doesn't exist. Choose an existing folder for the export.",
                    missing.display()
                ),
            ]
        );

        connection
            .execute_batch(
                "CREATE TABLE kunde (id VARCHAR, name VARCHAR, strasse VARCHAR, ort VARCHAR, ffa VARCHAR); \
                 INSERT INTO kunde VALUES ('K-1', 'Scala', 'Klosterstraße 5', 'Warendorf', '');",
            )
            .unwrap();
        let mut store = FillStore::default();
        let definition: &FillDefinition = store
            .set(
                "Kunde",
                crate::theater_source::TheaterSource::Flat {
                    table: "kunde".into(),
                    columns: crate::theater_source::FlatColumns {
                        id: "id".into(),
                        name: "name".into(),
                        ffa: "ffa".into(),
                        street: Some("strasse".into()),
                        postal_code: None,
                        city: Some("ort".into()),
                    },
                },
            )
            .unwrap();
        run(&connection, definition).unwrap();
        assert_eq!(
            preview(&connection, &store, "kunde", &ExportTarget::default()).unwrap_err().to_string(),
            "Theater ID K-1 of Kunde isn't a whole number, and the script names theaters only by whole numbers. \
             Check the ID column of the customer's table."
        );
    }

    #[test]
    fn numbers_get_thousands_separators_and_ids_must_be_whole_numbers() {
        assert_eq!([thousands(0), thousands(999), thousands(2217), thousands(1234567)], ["0", "999", "2,217", "1,234,567"]);
        assert_eq!(
            ["58", " 58 ", "-3", "5.0", "1e3", "", "-", "0x1"].map(whole_number),
            [Some(58), Some(58), Some(-3), None, None, None, None, None]
        );
    }

    #[test]
    fn the_conflicts_file_lists_each_difference_with_its_reference_cinema_and_assessment() {
        let connection = database();
        let mut store = decided(&connection, vec![]);
        let change = AssessmentChange { verdict: fill::AssessmentVerdict::TheaterRight, note: None };
        let definition = assess(&connection, &mut store, "TOBIS", "113", Some(change)).unwrap();
        mirror_decisions(&connection, &definition).unwrap();

        let files = built(&connection, &store, &ExportTarget::default());

        let lines: Vec<&str> = files.conflicts.trim_end().split("\r\n").collect();
        assert_eq!(lines[0], CONFLICT_COLUMNS.join(";"));
        assert_eq!(
            lines[1..],
            [
                format!(
                    "TOBIS;108;Cineplex;Deutschhausstr. 32;35037;Marburg;6001{}The customer has 6001, but the reference has \
                     it only for other cinemas: SHARC has it for Capitol, Biegenstr. 8, Marburg.;;;;",
                    ";".repeat(10)
                ),
                "TOBIS;113;Linden-Theater;Lindenstraße 16;50226;Frechen;15130;1513;SHARC;12;Linden-Theater;Lindenstr. 16;;\
                 Frechen;same;single;\"SHARC has 1513 for Linden-Theater, Lindenstr. 16, Frechen, which looks like the \
                 same cinema; the customer has 15130.\";theaterRight;;person;yes"
                    .to_owned(),
            ]
        );
        assert!(!files.conflicts.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn without_conflicts_the_conflicts_file_has_only_its_header() {
        let connection = database();
        connection
            .execute_batch("UPDATE tobis_Theater SET FFANr = 0 WHERE TheaterID IN (108, 113)")
            .unwrap();
        let store = decided(&connection, vec![]);
        let directory = std::env::temp_dir().join(format!("matchduck-export-conflicts-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();

        let result = export(&connection, &store, "tobis", &directory, &ExportTarget::default()).unwrap();

        assert_eq!(result.differs, 0);
        assert_eq!(
            fs::read_to_string(&result.conflicts).unwrap(),
            format!("{BOM}{}{CRLF}", CONFLICT_COLUMNS.join(";"))
        );
        fs::remove_dir_all(&directory).ok();
    }

    /// Made up: a customer with every case the scripts must get right, and a reference of one source.
    const SAFETY: &str = "CREATE TABLE ref_kino (\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, \"Straße\" VARCHAR, \
            Stadt VARCHAR, \"FFA ID\" VARCHAR); \
         INSERT INTO ref_kino VALUES (1, 'Orbit', 'Lindenallee 4', 'Musterstadt', '4101'), \
             (2, 'Sternlicht', 'Gartenweg 7', 'Neudorf', '4201'), (3, 'Capri', 'Hafenstr. 2', 'Neudorf', '4301'), \
             (4, 'Lux', 'Ringstr. 5', 'Neudorf', '4401'), (5, 'Palast', 'Schillerplatz 9', 'Neudorf', '4501'), \
             (6, 'Rio', 'Am Markt 3', 'Neudorf', '4601'), (7, 'Atlas', 'Talweg 8', 'Neudorf', '4701'); \
         CREATE TABLE kunde (TheaterID INTEGER, Theater VARCHAR, Strasse VARCHAR, Ort VARCHAR, FFANr INTEGER); \
         INSERT INTO kunde VALUES (1, 'Orbit', 'Lindenallee 4', 'Musterstadt', 0), \
             (2, 'Sternlicht', 'Gartenweg 7', 'Neudorf', NULL), (3, 'Kinowerk', 'Lindenallee 4', 'Musterstadt', 0), \
             (4, 'Capri', 'Hafenstr. 2', 'Neudorf', 4301), (5, 'Capri', 'Hafenstr. 2', 'Neudorf', 0), \
             (6, 'Lux', 'Ringstr. 5', 'Neudorf', 0), (7, 'Lux', 'Ringstr. 5', 'Neudorf', 0), \
             (8, 'Palast', 'Bahnhofstr. 1', 'Neudorf', 0), (9, 'Neon', 'Weg 1', 'Ostdorf', 0), \
             (10, 'Rio', 'Am Markt 3', 'Neudorf', 0), (11, 'Atlas', 'Talweg 8', 'Neudorf', 4702), \
             (12, 'Union', 'Feldweg 2', 'Ostdorf', 4999);";

    fn flat(table: &str, id: &str, name: &str, ffa: &str, street: &str, city: &str) -> TheaterSource {
        TheaterSource::Flat {
            table: table.into(),
            columns: FlatColumns {
                id: id.into(),
                name: name.into(),
                ffa: ffa.into(),
                street: Some(street.into()),
                postal_code: None,
                city: Some(city.into()),
            },
        }
    }

    /// The run with a decision of every kind, and `db_theater`, a copy of the customer's table to run the scripts on:
    /// 1 and 2 (NULL) auto, 3 rejected in the review, 4 has 4301, 5 accepted with 4301 knowingly, 6 accepted by the
    /// assistant, 7 open with 6's number, 8 accepted by the assistant and confirmed, 9 typed in, 10 an auto fill
    /// rejected, 11 differs, 12 has a number without a match.
    fn safety_case() -> (Connection, FillStore) {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(SAFETY).unwrap();
        let mut references = crate::reference::ReferenceStore::default();
        references
            .set(crate::reference::ReferenceSource {
                name: "REF".into(),
                tables: vec![flat("ref_kino", "Kino ID", "Kino Name", "FFA ID", "Straße", "Stadt")],
            })
            .unwrap();
        crate::reference::load(&connection, &references, None).unwrap();
        let mut store = FillStore::default();
        store.set("Kunde", flat("kunde", "TheaterID", "Theater", "FFANr", "Strasse", "Ort")).unwrap();
        run(&connection, &store.customers[0]).unwrap();
        let changes = [
            ("3", DecisionChange::Reject),
            ("5", DecisionChange::Accept { ffa_nr: 4301 }),
            ("9", DecisionChange::Accept { ffa_nr: 4901 }),
            ("10", DecisionChange::Reject),
        ];
        for (theater_id, change) in changes {
            let definition = decide(&connection, &mut store, "kunde", theater_id, change).unwrap();
            mirror_decisions(&connection, &definition).unwrap();
        }
        for (theater_id, ffa_nr) in [("6", 4401), ("8", 4501)] {
            let note = "Same name and address in the reference.";
            let definition =
                assistant_decide(&connection, &mut store, "kunde", theater_id, DecisionChange::Accept { ffa_nr }, note)
                    .unwrap();
            mirror_decisions(&connection, &definition).unwrap();
        }
        let ids = vec!["8".to_owned()];
        let definition = confirm(&mut store, "kunde", Some(ids.as_slice())).unwrap();
        mirror_decisions(&connection, &definition).unwrap();
        connection.execute_batch("CREATE TABLE db_theater AS SELECT TheaterID, FFANr FROM kunde").unwrap();
        (connection, store)
    }

    fn safety_scripts(connection: &Connection, store: &FillStore) -> Files {
        let run = read_run(connection, store, "kunde").unwrap();
        files(&run, &names(&ExportTarget::default()).unwrap(), at()).unwrap()
    }

    /// The script's `UPDATE`s as DuckDB runs them on `db_theater`: only the bracketed names change. Checks that it
    /// found as many as the script's `expected` count.
    fn duckdb_updates(script: &str) -> Vec<String> {
        let updates: Vec<String> = statements(script)
            .iter()
            .map(|statement| {
                statement
                    .replace("[dbo].[Theater]", "db_theater")
                    .replace("[TheaterID]", "\"TheaterID\"")
                    .replace("[FFANr]", "\"FFANr\"")
            })
            .collect();
        let expected: usize = script
            .lines()
            .find_map(|line| line.split(" AS skipped, ").nth(1))
            .and_then(|rest| rest.split(' ').next())
            .and_then(|count| count.parse().ok())
            .unwrap();
        assert_eq!(updates.len(), expected);
        assert!(updates.iter().all(|update| !update.contains(['[', ']'])), "{updates:?}");
        updates
    }

    /// Runs the statements; the rows they changed.
    fn execute(connection: &Connection, updates: &[String]) -> usize {
        updates.iter().map(|update| connection.execute(update, []).unwrap()).sum()
    }

    fn snapshot(connection: &Connection) -> BTreeMap<i64, Option<i64>> {
        let mut statement = connection.prepare("SELECT TheaterID, FFANr FROM db_theater").unwrap();
        let table = statement
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Option<i64>>(1)?)))
            .unwrap()
            .collect::<duckdb::Result<BTreeMap<_, _>>>()
            .unwrap();
        table
    }

    fn result_numbers(connection: &Connection) -> BTreeMap<i64, i64> {
        let mut statement = connection
            .prepare("SELECT CAST(theater_id AS BIGINT), ffa_nr FROM matchduck_fill_result")
            .unwrap();
        let numbers = statement
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))
            .unwrap()
            .collect::<duckdb::Result<BTreeMap<_, _>>>()
            .unwrap();
        numbers
    }

    /// The numbers that more than one theater has, with their theaters.
    fn duplicates(table: &BTreeMap<i64, Option<i64>>) -> BTreeMap<i64, Vec<i64>> {
        let mut holders: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
        for (id, number) in table {
            if let Some(number) = number.filter(|number| *number != 0) {
                holders.entry(number).or_default().push(*id);
            }
        }
        holders.retain(|_, ids| ids.len() > 1);
        holders
    }

    fn changed(before: &BTreeMap<i64, Option<i64>>, after: &BTreeMap<i64, Option<i64>>) -> BTreeMap<i64, Option<i64>> {
        after
            .iter()
            .filter(|(id, number)| before.get(*id) != Some(*number))
            .map(|(id, number)| (*id, *number))
            .collect()
    }

    #[test]
    fn the_scripts_run_on_a_copy_of_the_customer_table_fill_only_blanks_and_undo_cleanly() {
        let (connection, store) = safety_case();
        let files = safety_scripts(&connection, &store);
        let fill = duckdb_updates(&files.script);
        let undo = duckdb_updates(&files.undo);
        let expected = result_numbers(&connection);
        assert_eq!(expected, BTreeMap::from([(1, 4101), (2, 4201), (5, 4301), (6, 4401), (8, 4501), (9, 4901)]));
        let before = snapshot(&connection);
        assert!(duplicates(&before).is_empty());

        assert_eq!(execute(&connection, &fill), expected.len());

        let after = snapshot(&connection);
        for (id, number) in &before {
            if number.is_some_and(|number| number != 0) {
                assert_eq!(after[id], *number, "theater {id} had a number and must keep it");
            }
        }
        let filled: BTreeMap<i64, i64> =
            changed(&before, &after).into_iter().map(|(id, number)| (id, number.unwrap_or_default())).collect();
        assert_eq!(filled, expected);
        assert_eq!(duplicates(&after), BTreeMap::from([(4301, vec![4, 5])]));

        assert_eq!(execute(&connection, &fill), 0);
        assert_eq!(snapshot(&connection), after);

        assert_eq!(execute(&connection, &undo), expected.len());
        // A theater without a number goes back to 0, also where the dump had NULL.
        let mut original = before.clone();
        for id in expected.keys() {
            original.insert(*id, Some(before[id].unwrap_or_default()));
        }
        assert_eq!(snapshot(&connection), original);
        assert_eq!(changed(&before, &snapshot(&connection)), BTreeMap::from([(2, Some(0))]));

        assert_eq!(execute(&connection, &fill), expected.len());
        connection.execute_batch("UPDATE db_theater SET FFANr = 4299 WHERE TheaterID = 2").unwrap();
        assert_eq!(execute(&connection, &undo), expected.len() - 1);
        let mut kept = original.clone();
        kept.insert(2, Some(4299));
        assert_eq!(snapshot(&connection), kept);
    }

    #[test]
    fn the_fill_script_skips_theaters_and_numbers_that_changed_after_the_dump() {
        let (connection, store) = safety_case();
        let files = safety_scripts(&connection, &store);
        connection
            .execute_batch(
                "UPDATE db_theater SET FFANr = 4111 WHERE TheaterID = 1; \
                 UPDATE db_theater SET FFANr = 4201 WHERE TheaterID = 7; \
                 UPDATE db_theater SET FFANr = 4301 WHERE TheaterID = 3;",
            )
            .unwrap();
        let before = snapshot(&connection);

        assert_eq!(execute(&connection, &duckdb_updates(&files.script)), 3);

        let after = snapshot(&connection);
        assert_eq!(
            [after[&1], after[&2], after[&3], after[&5], after[&7]],
            [Some(4111), None, Some(4301), Some(0), Some(4201)]
        );
        assert_eq!(
            changed(&before, &after),
            BTreeMap::from([(6, Some(4401)), (8, Some(4501)), (9, Some(4901))])
        );
    }

    #[test]
    fn a_closed_theater_gets_no_update_and_is_listed_as_closed() {
        let connection = database();
        connection
            .execute_batch("UPDATE tobis_Theater SET Theater = 'Scala-Studio Filmtheater geschl.' WHERE TheaterID = 101")
            .unwrap();
        let store = decided(&connection, vec![]);

        let files = built(&connection, &store, &ExportTarget::default());

        assert_eq!(updated_ids(&files.script), ["102"]);
        assert!(files.script.contains("-- Left alone as closed: 1 theaters."));
        let row = files.report.split("\r\n").find(|line| line.starts_with("101;")).unwrap();
        assert!(
            row.starts_with(
                "101;Scala-Studio Filmtheater geschl.;Klosterstraße 5;48231;Warendorf;;;closed;\"The name marks the theater as closed;"
            ),
            "{row}"
        );
    }
}

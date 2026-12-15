//! The fill-in: decides per theater of one customer what happens to its FFA number (keep
//! it, flag it, fill it automatically, ask a person, or leave it empty) by comparing the
//! theaters with the reference, and remembers what the person decided. An assistant
//! connected over MCP can decide review rows and assess differences too; its decisions
//! count at once and stay marked until a person confirms them. Customers, decisions, and
//! assessments live in `fill.json`; a run replaces the customer's rows in the `matchduck_fill…`
//! tables, the view `matchduck_fill_result` holds the numbers to write, and the view
//! `matchduck_fill_conflicts` lists the theaters whose own number differs from the reference.
//! Each run also measures the matcher on the theaters that already have a number.

use std::collections::{BTreeMap, HashMap, HashSet};

use address_match::{Place, PlaceKey, Verdict, compare};
use duckdb::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::database::in_transaction;
use crate::error::{Error, Result};
use crate::matching::quote_literal;
use crate::reference::{
    ISSUES_TABLE, IssueSide, NUMBERS_TABLE, REFERENCE_TABLE, SOURCES_TABLE, count, describe, insert_rows, literal,
};
use crate::theater_source::{FfaValue, TheaterSource, ffa_number};

pub(crate) const FILL_TABLE: &str = "matchduck_fill";
const CANDIDATES_TABLE: &str = "matchduck_fill_candidates";
const DECISIONS_TABLE: &str = "matchduck_fill_decisions";
const ASSESSMENTS_TABLE: &str = "matchduck_fill_assessments";
pub(crate) const RUNS_TABLE: &str = "matchduck_fill_runs";
pub(crate) const RESULT_VIEW: &str = "matchduck_fill_result";
pub(crate) const CONFLICTS_VIEW: &str = "matchduck_fill_conflicts";
/// The columns of [`CONFLICTS_VIEW`], in its order.
pub(crate) const CONFLICT_COLUMNS: [&str; 21] = [
    "customer", "theater_id", "name", "street", "postal_code", "city", "their_ffa", "reference_ffa",
    "reference_source", "reference_id", "reference_name", "reference_street", "reference_postal_code",
    "reference_city", "match", "number_status", "reason", "assessment", "assessment_note", "assessed_by",
    "assessment_confirmed",
];
/// A theater the fill may give a number: it has none and isn't flagged.
const FILLABLE: &str = "f.current_ffa IS NULL AND f.status IN ('auto', 'review', 'none')";
const MAX_FFA: u32 = 9_999_999;
const CLOSED_BY_NAME: &str = "The name marks the theater as closed; matchduck leaves closed theaters alone.";
const CLOSED_BY_FLAG: &str =
    "The customer's data flags the theater as closed (Geschlossen); matchduck leaves closed theaters alone.";
/// The longest note the assistant may give, in characters.
const MAX_NOTE: usize = 500;
/// Columns that `matchduck_fill_decisions` got after its first version, added to an older table.
const LATER_DECISION_COLUMNS: [(&str, &str); 4] = [
    ("decided_by", "VARCHAR DEFAULT 'person'"),
    ("note", "VARCHAR"),
    ("confirmed", "BOOLEAN DEFAULT true"),
    ("decided_at", "VARCHAR"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Decision {
    Accept { ffa_nr: u32 },
    Reject,
    /// The assistant's choice where it may not accept; never exported, a person accepts it or not.
    Suggest { ffa_nr: u32 },
}

/// Who made a decision or an assessment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DecidedBy {
    #[default]
    Person,
    Assistant,
}

impl DecidedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            DecidedBy::Person => "person",
            DecidedBy::Assistant => "assistant",
        }
    }

    fn parse(name: &str) -> DecidedBy {
        if name == "assistant" { DecidedBy::Assistant } else { DecidedBy::Person }
    }
}

/// A stored decision. A person's is confirmed; an assistant's counts at once but stays
/// unconfirmed until a person confirms it. Files without `by`, `note`, and `confirmed`
/// hold a person's decisions; `at` is None in files from before it was kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Decided {
    #[serde(flatten)]
    pub decision: Decision,
    #[serde(default)]
    pub by: DecidedBy,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default = "confirmed_by_default")]
    pub confirmed: bool,
    /// When it was decided or confirmed, UTC, as `2026-12-11T14:32:05Z`.
    #[serde(default)]
    pub at: Option<String>,
}

impl Decided {
    pub fn by_person(decision: Decision) -> Decided {
        Decided { decision, by: DecidedBy::Person, note: None, confirmed: true, at: None }
    }
}

fn confirmed_by_default() -> bool {
    true
}

/// The time a decision, an assessment, or a confirmation gets: now, UTC.
pub(crate) fn decided_at() -> String {
    chrono::Utc::now().format(crate::backup::TIME_FORMAT).to_string()
}

/// What someone thinks of a difference; no number changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AssessmentVerdict {
    /// The theater's own number looks right.
    TheaterRight,
    /// The reference's number looks right; someone should check the customer database.
    ReferenceRight,
    Unclear,
}

const VERDICTS: [(AssessmentVerdict, &str); 3] = [
    (AssessmentVerdict::TheaterRight, "theaterRight"),
    (AssessmentVerdict::ReferenceRight, "referenceRight"),
    (AssessmentVerdict::Unclear, "unclear"),
];

impl AssessmentVerdict {
    /// The name in `matchduck_fill_assessments.verdict`.
    pub fn as_str(self) -> &'static str {
        VERDICTS
            .iter()
            .find(|(verdict, _)| *verdict == self)
            .map(|(_, name)| *name)
            .unwrap_or_default()
    }

    fn parse(name: &str) -> Option<AssessmentVerdict> {
        VERDICTS
            .iter()
            .find(|(_, known)| *known == name)
            .map(|(verdict, _)| *verdict)
    }

    /// The verdict in words, for the script and the report.
    pub fn plain(self) -> &'static str {
        match self {
            AssessmentVerdict::TheaterRight => "the customer's number looks right",
            AssessmentVerdict::ReferenceRight => "the reference looks right",
            AssessmentVerdict::Unclear => "unclear",
        }
    }
}

/// An assessment of a `differs` theater, confirmed like a [`Decided`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    pub verdict: AssessmentVerdict,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub by: DecidedBy,
    #[serde(default = "confirmed_by_default")]
    pub confirmed: bool,
    #[serde(default)]
    pub at: Option<String>,
}

/// An assessment as a person sends it.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssessmentChange {
    pub verdict: AssessmentVerdict,
    #[serde(default)]
    pub note: Option<String>,
}

/// A decision as the review sends it; `Clear` removes the stored one.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum DecisionChange {
    Accept { ffa_nr: u32 },
    Reject,
    Suggest { ffa_nr: u32 },
    Clear,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FillDefinition {
    pub name: String,
    pub source: TheaterSource,
    /// Keyed by the customer's theater ID as text.
    #[serde(default)]
    pub decisions: BTreeMap<String, Decided>,
    /// Of `differs` theaters, keyed like the decisions.
    #[serde(default)]
    pub assessments: BTreeMap<String, Assessment>,
}

/// The content of `fill.json`, customers in the order they were added.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FillStore {
    pub customers: Vec<FillDefinition>,
}

impl FillStore {
    /// Sets the source of the customer of the same name, ignoring case, and keeps its
    /// decisions; a new customer goes last.
    pub fn set(&mut self, name: &str, source: TheaterSource) -> Result<&FillDefinition> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Match(
                "Give the customer a name, such as TOBIS.".to_owned(),
            ));
        }
        let index = match self.position(name) {
            Some(index) => {
                let customer = &mut self.customers[index];
                customer.name = name.to_owned();
                customer.source = source;
                index
            }
            None => {
                self.customers.push(FillDefinition {
                    name: name.to_owned(),
                    source,
                    decisions: BTreeMap::new(),
                    assessments: BTreeMap::new(),
                });
                self.customers.len() - 1
            }
        };
        Ok(&self.customers[index])
    }

    pub fn remove(&mut self, name: &str) {
        self.customers
            .retain(|customer| !customer.name.eq_ignore_ascii_case(name.trim()));
    }

    pub(crate) fn position(&self, name: &str) -> Option<usize> {
        self.customers
            .iter()
            .position(|customer| customer.name.eq_ignore_ascii_case(name.trim()))
    }
}

pub(crate) fn no_customer(name: &str) -> Error {
    Error::Match(format!(
        "There is no fill for {}. Run the fill for it first.",
        name.trim()
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillStatus {
    HasNumber,
    Differs,
    Auto,
    Review,
    None,
    /// Marked as closed in the customer's data; left alone whether it has a number or not.
    Closed,
}

const STATUSES: [(FillStatus, &str); 6] = [
    (FillStatus::HasNumber, "hasNumber"),
    (FillStatus::Differs, "differs"),
    (FillStatus::Auto, "auto"),
    (FillStatus::Review, "review"),
    (FillStatus::None, "none"),
    (FillStatus::Closed, "closed"),
];

impl FillStatus {
    /// The name in `matchduck_fill.status`.
    pub fn as_str(self) -> &'static str {
        STATUSES
            .iter()
            .find(|(status, _)| *status == self)
            .map(|(_, name)| *name)
            .unwrap_or_default()
    }

    pub(crate) fn parse(name: &str) -> FillStatus {
        STATUSES
            .iter()
            .find(|(_, known)| *known == name)
            .map_or(FillStatus::None, |(status, _)| *status)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FillCustomer {
    pub customer: String,
    pub source: TheaterSource,
    /// When the last run started, UTC; None before the first run.
    pub ran_at: Option<String>,
    /// Set when the customer's tables are missing; the counts are then from the last run.
    pub problem: Option<String>,
    /// Set when the reference changed since the last run: the rows, the counts, and the export
    /// are then from the old reference.
    pub outdated: Option<String>,
    /// What the last run decided, as one value: equal for two runs that read the same theaters and
    /// gave them the same status and proposal. None before the first run and for older runs.
    pub run_stamp: Option<String>,
    pub counts: FillCounts,
    pub check: SelfCheck,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FillCounts {
    pub theaters: u64,
    pub has_number: u64,
    pub differs: u64,
    pub auto: u64,
    pub review: u64,
    pub none: u64,
    pub closed: u64,
    pub accepted: u64,
    pub rejected: u64,
    /// Decisions for theaters that have a number now, or that the last run didn't read, and
    /// assessments for theaters that no longer differ.
    pub obsolete: u64,
    /// Rows of `matchduck_fill_result`.
    pub to_fill: u64,
    /// Rows of `matchduck_fill_result` that the assistant accepted and no person confirmed.
    pub to_fill_assistant: u64,
    /// The assistant's unconfirmed decisions on review rows, without its suggestions.
    pub assistant_decisions: u64,
    /// The assistant's suggestions on review rows, waiting for a person to accept them or not.
    pub assistant_suggestions: u64,
    /// The assistant's unconfirmed assessments of current differences.
    pub assistant_assessments: u64,
    /// Assessments of current differences.
    pub assessed: u64,
}

/// The `auto` rules without the ones about the customer's other theaters (a number in use, or
/// two theaters getting one number), applied to the theaters that have a number. A number counts
/// as disputed here only when reference rows of other tables than the customer's own dispute it:
/// otherwise every disagreement with the customer would be `undecided`, never `wrong`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfCheck {
    pub known: u64,
    pub correct: u64,
    pub wrong: u64,
    pub undecided: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FillRow {
    pub theater_id: String,
    pub name: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub current_ffa: Option<u32>,
    pub status: FillStatus,
    pub reason: Option<String>,
    pub proposed_ffa: Option<u32>,
    pub number_in_use: bool,
    /// The customer's theaters that hold `proposed_ffa`, by ID.
    pub number_holders: Vec<String>,
    pub decision: Option<Decided>,
    pub assessment: Option<Assessment>,
    pub candidates: Vec<FillCandidate>,
    /// For a `differs` theater: the reference rows that have its own number, without the rows of the
    /// customer's own table, sources in their order. Empty for other statuses.
    pub reference_holders: Vec<IssueSide>,
}

/// One page of rows and how many match the filter in all.
pub struct FillPage {
    pub total: u64,
    pub rows: Vec<FillRow>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FillCandidate {
    pub ffa_nr: u32,
    /// `same`, `sameAddress`, or `sameName`.
    pub verdict: String,
    pub score: f64,
    /// `confirmed`, `single`, or `disputed`.
    pub number_status: String,
    pub source: String,
    pub id: String,
    pub name: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
}

/// One theater of the customer, as [`TheaterSource::select_sql`] gives it.
struct Theater {
    id: String,
    name: Option<String>,
    street: Option<String>,
    postal_code: Option<String>,
    city: Option<String>,
    raw_ffa: String,
    ffa: FfaValue,
    /// Why the theater counts as closed, when it does.
    closed: Option<&'static str>,
    key: PlaceKey,
}

/// One row of `matchduck_reference` with its number's status.
struct Reference {
    side: IssueSide,
    number: u32,
    status: String,
    /// The number is disputed between reference rows that aren't from the customer's own table.
    disputed_elsewhere: bool,
    key: PlaceKey,
}

/// The best pair of a theater with the reference rows of one number.
#[derive(Clone, Copy)]
struct Candidate {
    reference: usize,
    number: u32,
    verdict: Verdict,
    score: f64,
}

struct Judged {
    status: FillStatus,
    reason: Option<String>,
    proposed: Option<u32>,
    number_in_use: bool,
    candidates: Vec<Candidate>,
}

/// Why no candidate qualifies, in the order the review names them.
enum Failure {
    OtherAtAddress,
    OnlyName,
    Several,
    Disputed,
    UnusualNumber,
    OpenAirNumber,
    InUse(Vec<String>),
    WouldGet(Vec<String>),
}

/// Reads the customer's theaters, compares them with the reference, and replaces the
/// customer's rows, run, and mirrored decisions in one transaction.
#[cfg(test)]
pub fn run(connection: &Connection, definition: &FillDefinition) -> Result<FillCustomer> {
    in_transaction(connection, || run_in_transaction(connection, definition))
}

pub fn run_in_transaction(connection: &Connection, definition: &FillDefinition) -> Result<FillCustomer> {
    let catalog = Catalog::read(connection)?;
    let sql = definition.source.select_sql(&catalog)?;
    let own_table = definition.source.main_table();
    let references = read_references(connection, own_table)?;
    let stamp = reference_stamp(connection, own_table)?;
    let closed_sql = definition.source.closed_ids_sql(&catalog)?;
    let theaters = read_theaters(connection, &sql, closed_sql.as_deref())?;
    let (judged, check) = judge(&theaters, &references);
    let customer = definition.name.as_str();
    ensure_tables(connection)?;
    if theaters.is_empty() && connection.query_row(
        &format!("SELECT EXISTS (SELECT 1 FROM {FILL_TABLE} WHERE lower(customer) = lower(?))"),
        [customer],
        |row| row.get::<_, bool>(0),
    )? {
        return Err(Error::Match(format!(
            "No theaters with an ID were found for {customer}. The previous run was kept."
        )));
    }
    for table in [FILL_TABLE, CANDIDATES_TABLE, RUNS_TABLE] {
        connection.execute(
            &format!("DELETE FROM {table} WHERE lower(customer) = lower(?)"),
            params![customer],
        )?;
    }
    insert_rows(
        connection,
        FILL_TABLE,
        theaters.iter().zip(&judged).map(|(theater, judged)| {
            vec![
                literal(Some(customer)),
                literal(Some(&theater.id)),
                literal(theater.name.as_deref()),
                literal(theater.street.as_deref()),
                literal(theater.postal_code.as_deref()),
                literal(theater.city.as_deref()),
                number_sql(match theater.ffa {
                    FfaValue::Number(number) => Some(number),
                    _ => None,
                }),
                literal(Some(judged.status.as_str())),
                literal(judged.reason.as_deref()),
                number_sql(judged.proposed),
                judged.number_in_use.to_string(),
                "CAST(now() AS TIMESTAMP)".to_owned(),
            ]
        }),
    )?;
    insert_rows(
        connection,
        CANDIDATES_TABLE,
        theaters.iter().zip(&judged).flat_map(|(theater, judged)| {
            judged.candidates.iter().enumerate().map(|(rank, candidate)| {
                let reference = &references[candidate.reference];
                let side = &reference.side;
                vec![
                    literal(Some(customer)),
                    literal(Some(&theater.id)),
                    (rank + 1).to_string(),
                    candidate.number.to_string(),
                    literal(Some(verdict_name(candidate.verdict))),
                    candidate.score.to_string(),
                    literal(Some(&reference.status)),
                    literal(Some(&side.source)),
                    literal(Some(&side.id)),
                    literal(Some(&side.name)),
                    literal(Some(&side.street)),
                    literal(Some(&side.postal_code)),
                    literal(Some(&side.city)),
                ]
            })
        }),
    )?;
    let run_stamp: String = connection.query_row(
        &format!(
            "SELECT CAST(count(*) AS VARCHAR) || ':' || CAST(coalesce(sum(CAST(hash(theater_id, status, \
                 proposed_ffa, name, street, postal_code, city) AS HUGEINT)), 0) AS VARCHAR) \
             FROM {FILL_TABLE} WHERE lower(customer) = lower(?)"
        ),
        params![customer],
        |row| row.get(0),
    )?;
    connection.execute(
        &format!(
            "INSERT INTO {RUNS_TABLE} (customer, source_table, ran_at, known, correct, wrong, undecided, \
                 reference_stamp, run_stamp) \
             VALUES (?, ?, CAST(now() AS TIMESTAMP), ?, ?, ?, ?, ?, ?)"
        ),
        params![
            customer,
            own_table,
            check.known as i64,
            check.correct as i64,
            check.wrong as i64,
            check.undecided as i64,
            stamp,
            run_stamp
        ],
    )?;
    write_decisions(connection, definition)?;
    summary(connection, &catalog, true, definition)
}

/// Checks a decision against the last run. The caller mirrors and saves the changed store.
pub fn decide(
    connection: &Connection,
    store: &mut FillStore,
    customer: &str,
    theater_id: &str,
    change: DecisionChange,
) -> Result<FillDefinition> {
    let index = store.position(customer).ok_or_else(|| no_customer(customer))?;
    let name = store.customers[index].name.clone();
    let theater_id = theater_id.trim();
    let found = if tables_exist(connection)? {
        let mut statement = connection.prepare(&format!(
            "SELECT current_ffa, status FROM {FILL_TABLE} WHERE lower(customer) = lower(?) AND theater_id = ?"
        ))?;
        let mut rows = statement.query_map(params![name, theater_id], |row| {
            Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, String>(1)?))
        })?;
        rows.next().transpose()?
    } else {
        None
    };
    let Some((current, status)) = found else {
        return Err(Error::Match(format!(
            "Theater {theater_id} isn't in the last fill run for {name}. Run the fill again, or choose another theater."
        )));
    };
    let decisions = &mut store.customers[index].decisions;
    match change {
        DecisionChange::Accept { ffa_nr } => {
            check_accept(&name, theater_id, current, FillStatus::parse(&status), ffa_nr)?;
            let decided = Decided { at: Some(decided_at()), ..Decided::by_person(Decision::Accept { ffa_nr }) };
            decisions.insert(theater_id.to_owned(), decided);
        }
        DecisionChange::Reject => {
            let decided = Decided { at: Some(decided_at()), ..Decided::by_person(Decision::Reject) };
            decisions.insert(theater_id.to_owned(), decided);
        }
        DecisionChange::Suggest { .. } => {
            return Err(Error::Match(format!(
                "Only the assistant suggests a number. Accept the number for theater {theater_id}, or leave it without one."
            )));
        }
        DecisionChange::Clear => {
            decisions.remove(theater_id);
        }
    }
    Ok(store.customers[index].clone())
}

/// Refuses to accept `ffa_nr` for a theater of the last run that has a number or an invalid one,
/// or is closed, or when `ffa_nr` isn't an FFA number.
pub(crate) fn check_accept(
    customer: &str,
    theater_id: &str,
    current: Option<i64>,
    status: FillStatus,
    ffa_nr: u32,
) -> Result<()> {
    if let Some(current) = current {
        return Err(Error::Match(format!(
            "Theater {theater_id} already has FFA number {current}; matchduck never overwrites a number."
        )));
    }
    if status == FillStatus::Differs {
        return Err(Error::Match(format!(
            "Theater {theater_id} has an FFA number that isn't a number; correct it in the data of {customer}. \
             matchduck never overwrites a number."
        )));
    }
    if status == FillStatus::Closed {
        return Err(Error::Match(format!(
            "Theater {theater_id} is marked as closed in the data of {customer}; matchduck leaves closed theaters alone."
        )));
    }
    if ffa_nr == 0 || ffa_nr > MAX_FFA {
        return Err(Error::Match(format!(
            "{ffa_nr} isn't an FFA number. Give a number of up to 7 digits for theater {theater_id}."
        )));
    }
    Ok(())
}

/// The assistant's decision on a review row, applied to `store` like [`decide`]. It may
/// accept only a candidate's number that no other theater holds or gets and that the
/// reference doesn't dispute, and suggest only a candidate's number that it may not accept;
/// it never touches a person's or a confirmed decision, and gives a reason for every decision.
pub fn assistant_decide(
    connection: &Connection,
    store: &mut FillStore,
    customer: &str,
    theater_id: &str,
    change: DecisionChange,
    note: &str,
) -> Result<FillDefinition> {
    let index = store.position(customer).ok_or_else(|| no_customer(customer))?;
    let name = store.customers[index].name.clone();
    let theater_id = theater_id.trim();
    let row = row(connection, &name, theater_id)?;
    if row.status != FillStatus::Review {
        return Err(wrong_status(&row, FillStatus::Review));
    }
    if let Some(existing) = store.customers[index].decisions.get(theater_id) {
        if existing.by == DecidedBy::Person || existing.confirmed {
            return Err(Error::Match(format!(
                "A person decided theater {theater_id} already; the assistant can't change or clear that decision. \
                 Leave the theater as it is."
            )));
        }
    }
    let decision = match change {
        DecisionChange::Clear => {
            store.customers[index].decisions.remove(theater_id);
            return Ok(store.customers[index].clone());
        }
        DecisionChange::Reject => Decision::Reject,
        DecisionChange::Accept { ffa_nr } => {
            let candidate = assistant_candidate(&row, ffa_nr)?;
            if let Some(refusal) = left_to_a_person(connection, &name, &row, candidate)? {
                return Err(Error::Match(format!(
                    "{refusal} Leave it open, suggest {ffa_nr} for a person to accept, or choose noNumber if the \
                     candidate is clearly another venue."
                )));
            }
            Decision::Accept { ffa_nr }
        }
        DecisionChange::Suggest { ffa_nr } => {
            let candidate = assistant_candidate(&row, ffa_nr)?;
            if left_to_a_person(connection, &name, &row, candidate)?.is_none() {
                return Err(Error::Match(format!(
                    "Nothing keeps the assistant from accepting {ffa_nr} for theater {theater_id}; a suggestion is only \
                     for a number the reference disputes or another theater has or gets. Accept it if you are confident."
                )));
            }
            Decision::Suggest { ffa_nr }
        }
    };
    let note = assistant_note(note, theater_id)?;
    store.customers[index].decisions.insert(
        theater_id.to_owned(),
        Decided { decision, by: DecidedBy::Assistant, note: Some(note), confirmed: false, at: Some(decided_at()) },
    );
    Ok(store.customers[index].clone())
}

/// A person's assessment of a `differs` theater; None clears it. It replaces the
/// assistant's assessment, if any.
pub fn assess(
    connection: &Connection,
    store: &mut FillStore,
    customer: &str,
    theater_id: &str,
    change: Option<AssessmentChange>,
) -> Result<FillDefinition> {
    let index = store.position(customer).ok_or_else(|| no_customer(customer))?;
    let name = store.customers[index].name.clone();
    let theater_id = theater_id.trim();
    let row = row(connection, &name, theater_id)?;
    if row.status != FillStatus::Differs {
        return Err(Error::Match(format!(
            "Theater {theater_id} doesn't differ from the reference in the last run, so there is nothing to assess. \
             Run the fill again if the data changed."
        )));
    }
    let assessment = match change {
        Some(change) => {
            let note = clean_note(change.note.as_deref().unwrap_or_default());
            if note.chars().count() > MAX_NOTE {
                return Err(note_too_long(&note, theater_id));
            }
            Some(Assessment {
                verdict: change.verdict,
                note: (!note.is_empty()).then_some(note),
                by: DecidedBy::Person,
                confirmed: true,
                at: Some(decided_at()),
            })
        }
        None => None,
    };
    let assessments = &mut store.customers[index].assessments;
    match assessment {
        Some(assessment) => {
            assessments.insert(theater_id.to_owned(), assessment);
        }
        None => {
            assessments.remove(theater_id);
        }
    }
    Ok(store.customers[index].clone())
}

/// The assistant's assessment of a `differs` theater; None clears its own unconfirmed one.
pub fn assistant_assess(
    connection: &Connection,
    store: &mut FillStore,
    customer: &str,
    theater_id: &str,
    verdict: Option<AssessmentVerdict>,
    note: &str,
) -> Result<FillDefinition> {
    let index = store.position(customer).ok_or_else(|| no_customer(customer))?;
    let name = store.customers[index].name.clone();
    let theater_id = theater_id.trim();
    let row = row(connection, &name, theater_id)?;
    if row.status != FillStatus::Differs {
        return Err(wrong_status(&row, FillStatus::Differs));
    }
    if let Some(existing) = store.customers[index].assessments.get(theater_id) {
        if existing.by == DecidedBy::Person || existing.confirmed {
            return Err(Error::Match(format!(
                "A person assessed theater {theater_id} already; the assistant can't change or clear that \
                 assessment. Leave the theater as it is."
            )));
        }
    }
    let assessment = match verdict {
        Some(verdict) => Some(Assessment {
            verdict,
            note: Some(assistant_note(note, theater_id)?),
            by: DecidedBy::Assistant,
            confirmed: false,
            at: Some(decided_at()),
        }),
        None => None,
    };
    let assessments = &mut store.customers[index].assessments;
    match assessment {
        Some(assessment) => {
            assessments.insert(theater_id.to_owned(), assessment);
        }
        None => {
            assessments.remove(theater_id);
        }
    }
    Ok(store.customers[index].clone())
}

/// Confirms the assistant's decisions and assessments of the customer, for the given
/// theaters or all; they keep their note and stay marked as the assistant's, and get the time
/// of the confirmation. A suggestion isn't confirmed: a person accepts its number instead.
pub fn confirm(store: &mut FillStore, customer: &str, theater_ids: Option<&[String]>) -> Result<FillDefinition> {
    let index = store.position(customer).ok_or_else(|| no_customer(customer))?;
    let at = decided_at();
    let wanted = |theater_id: &str| match theater_ids {
        None => true,
        Some(ids) => ids.iter().any(|id| id.trim() == theater_id),
    };
    let definition = &mut store.customers[index];
    for (theater_id, decided) in definition.decisions.iter_mut() {
        let suggestion = matches!(decided.decision, Decision::Suggest { .. });
        if decided.by == DecidedBy::Assistant && !suggestion && wanted(theater_id.as_str()) {
            decided.confirmed = true;
            decided.at = Some(at.clone());
        }
    }
    for (theater_id, assessment) in definition.assessments.iter_mut() {
        if assessment.by == DecidedBy::Assistant && wanted(theater_id.as_str()) {
            assessment.confirmed = true;
            assessment.at = Some(at.clone());
        }
    }
    Ok(definition.clone())
}

fn wrong_status(row: &FillRow, wanted: FillStatus) -> Error {
    let rule = match wanted {
        FillStatus::Differs => {
            "only a theater with the status differs gets an assessment. Use fill_decide for a theater in the review."
        }
        _ => "the assistant decides only theaters with the status review. Use fill_assess for a theater that differs.",
    };
    Error::Match(format!(
        "Theater {} has the status {} in the last run; {rule}",
        row.theater_id,
        row.status.as_str()
    ))
}

/// The candidate with `ffa_nr`; the assistant may accept or suggest only a candidate's number.
fn assistant_candidate(row: &FillRow, ffa_nr: u32) -> Result<&FillCandidate> {
    row.candidates.iter().find(|candidate| candidate.ffa_nr == ffa_nr).ok_or_else(|| {
        let numbers: Vec<String> = row.candidates.iter().map(|candidate| candidate.ffa_nr.to_string()).collect();
        Error::Match(format!(
            "{ffa_nr} isn't a candidate of theater {}; the assistant may accept only a candidate's number \
             ({}). Choose noNumber if no candidate is this cinema, or leave the theater for a person.",
            row.theater_id,
            numbers.join(", ")
        ))
    })
}

/// Why a person, not the assistant, gives this candidate's number: the reference disputes it, or
/// another theater of the customer has or gets it. None when nothing stands against accepting it.
fn left_to_a_person(
    connection: &Connection,
    customer: &str,
    row: &FillRow,
    candidate: &FillCandidate,
) -> Result<Option<String>> {
    let theater_id = row.theater_id.as_str();
    let ffa_nr = candidate.ffa_nr;
    if candidate.number_status == "disputed" {
        return Ok(Some(format!("The reference disputes {ffa_nr}, so a person decides theater {theater_id}.")));
    }
    let holders = theater_ids_with(
        connection,
        &format!(
            "SELECT theater_id FROM {FILL_TABLE} WHERE lower(customer) = lower(?) AND current_ffa = ? AND theater_id <> ? \
             ORDER BY TRY_CAST(theater_id AS BIGINT) NULLS LAST, theater_id"
        ),
        customer,
        ffa_nr,
        theater_id,
    )?;
    if !holders.is_empty() {
        return Ok(Some(format!(
            "{} {ffa_nr} already, so a person decides theater {theater_id}: one number on two theaters needs a \
             person's judgement.",
            theaters_with(&holders, "has", "have")
        )));
    }
    let getting = theater_ids_with(
        connection,
        &format!(
            "SELECT theater_id FROM {RESULT_VIEW} WHERE lower(customer) = lower(?) AND ffa_nr = ? AND theater_id <> ? \
             ORDER BY TRY_CAST(theater_id AS BIGINT) NULLS LAST, theater_id"
        ),
        customer,
        ffa_nr,
        theater_id,
    )?;
    if !getting.is_empty() {
        return Ok(Some(format!(
            "{} {ffa_nr} in the export already, so a person decides theater {theater_id}: one number on two \
             theaters needs a person's judgement.",
            theaters_with(&getting, "gets", "get")
        )));
    }
    Ok(None)
}

fn theater_ids_with(connection: &Connection, sql: &str, customer: &str, number: u32, except: &str) -> Result<Vec<String>> {
    let mut statement = connection.prepare(sql)?;
    let ids = statement
        .query_map(params![customer, number as i64, except], |row| row.get::<_, String>(0))?
        .collect::<duckdb::Result<Vec<_>>>()?;
    Ok(ids)
}

fn theaters_with(ids: &[String], one: &str, several: &str) -> String {
    match ids {
        [id] => format!("Theater {id} {one}"),
        ids => format!("Theaters {} {several}", ids.join(", ")),
    }
}

/// One line, at most [`MAX_NOTE`] characters, and not empty: a person reads it when checking.
fn assistant_note(note: &str, theater_id: &str) -> Result<String> {
    let note = clean_note(note);
    if note.is_empty() {
        return Err(Error::Match(format!(
            "Give a note for theater {theater_id}: one sentence on what convinced you. A person reads it when \
             checking the assistant's decisions."
        )));
    }
    if note.chars().count() > MAX_NOTE {
        return Err(note_too_long(&note, theater_id));
    }
    Ok(note)
}

fn clean_note(note: &str) -> String {
    note.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn note_too_long(note: &str, theater_id: &str) -> Error {
    Error::Match(format!(
        "The note for theater {theater_id} has {} characters; keep it to {MAX_NOTE}, one sentence on what convinced you.",
        note.chars().count()
    ))
}

/// Copies the customer's decisions and assessments from `fill.json` into the tables the
/// result view and the rows join.
#[cfg(test)]
pub fn mirror_decisions(connection: &Connection, definition: &FillDefinition) -> Result<()> {
    in_transaction(connection, || mirror_decisions_in_transaction(connection, definition))
}

pub fn mirror_decisions_in_transaction(connection: &Connection, definition: &FillDefinition) -> Result<()> {
    ensure_tables(connection)?;
    write_decisions(connection, definition)
}

/// The customer's numbers of `matchduck_fill_result` by theater ID, as they are with the decisions
/// of `definition`; the tables stay as they were.
pub(crate) fn result_with(connection: &Connection, definition: &FillDefinition) -> Result<BTreeMap<String, u32>> {
    connection.execute_batch("BEGIN TRANSACTION")?;
    let numbers = write_decisions(connection, definition).and_then(|()| {
        let mut statement = connection.prepare(&format!(
            "SELECT theater_id, ffa_nr FROM {RESULT_VIEW} WHERE lower(customer) = lower(?)"
        ))?;
        let numbers = statement
            .query_map(params![definition.name], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?
            .collect::<duckdb::Result<Vec<_>>>()?;
        Ok(numbers
            .into_iter()
            .filter_map(|(theater_id, number)| Some((theater_id, u32::try_from(number).ok()?)))
            .collect())
    });
    connection.execute_batch("ROLLBACK")?;
    numbers
}

/// The customers that have a run in the tables.
pub fn customers_with_run(connection: &Connection) -> Result<Vec<String>> {
    if !first_tables_exist(connection)? {
        return Ok(Vec::new());
    }
    let mut statement = connection.prepare(&format!("SELECT DISTINCT customer FROM {RUNS_TABLE}"))?;
    let customers = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<duckdb::Result<Vec<_>>>()?;
    Ok(customers)
}

/// True when the fill tables come from an older version of matchduck; [`upgrade`] brings
/// them up to date.
pub fn needs_upgrade(connection: &Connection) -> Result<bool> {
    Ok(first_tables_exist(connection)? && (!tables_exist(connection)? || !view_exists(connection, CONFLICTS_VIEW)?))
}

/// Adds the tables and columns that later versions need, keeping every row.
pub fn upgrade(connection: &Connection) -> Result<()> {
    in_transaction(connection, || ensure_tables(connection))
}

/// Removes the customer's rows, run, decisions, and assessments from the tables.
pub fn remove_customer_in_transaction(connection: &Connection, customer: &str) -> Result<()> {
    if !first_tables_exist(connection)? {
        return Ok(());
    }
    ensure_tables(connection)?;
    for table in [FILL_TABLE, CANDIDATES_TABLE, DECISIONS_TABLE, ASSESSMENTS_TABLE, RUNS_TABLE] {
        connection.execute(
            &format!("DELETE FROM {table} WHERE lower(customer) = lower(?)"),
            params![customer.trim()],
        )?;
    }
    Ok(())
}

/// One summary per customer of `store`; reading creates nothing.
pub fn overview(connection: &Connection, store: &FillStore) -> Result<Vec<FillCustomer>> {
    let catalog = Catalog::read(connection)?;
    let exists = tables_exist(connection)?;
    store
        .customers
        .iter()
        .map(|definition| summary(connection, &catalog, exists, definition))
        .collect()
}

pub fn customer_summary(connection: &Connection, definition: &FillDefinition) -> Result<FillCustomer> {
    let catalog = Catalog::read(connection)?;
    summary(connection, &catalog, tables_exist(connection)?, definition)
}

/// The customer's rows of the last run, ordered by theater ID as a number; all statuses
/// when `status` is None.
pub fn rows(
    connection: &Connection,
    customer: &str,
    status: Option<FillStatus>,
    limit: usize,
) -> Result<Vec<FillRow>> {
    let filter = status.map_or(String::new(), |status| {
        format!(" AND f.status = {}", quote_literal(status.as_str()))
    });
    read_rows(connection, customer, &filter, 0, limit)
}

/// The customer's `review` or `differs` rows from `offset` on, for the assistant; with
/// `undecided_only`, without the rows that have a decision or an assessment.
pub fn page(
    connection: &Connection,
    customer: &str,
    status: FillStatus,
    undecided_only: bool,
    offset: usize,
    limit: usize,
) -> Result<FillPage> {
    if !tables_exist(connection)? {
        return Ok(FillPage { total: 0, rows: Vec::new() });
    }
    let mut filter = format!(" AND f.status = {}", quote_literal(status.as_str()));
    if undecided_only {
        filter.push_str(if status == FillStatus::Differs { " AND a.verdict IS NULL" } else { " AND d.kind IS NULL" });
    }
    let total = count(connection.query_row(
        &format!("SELECT count(*) FROM {} WHERE lower(f.customer) = lower(?){filter}", joined_tables()),
        params![customer.trim()],
        |row| row.get(0),
    )?);
    let rows = read_rows(connection, customer, &filter, offset, limit)?;
    Ok(FillPage { total, rows })
}

pub fn row(connection: &Connection, customer: &str, theater_id: &str) -> Result<FillRow> {
    let filter = format!(" AND f.theater_id = {}", quote_literal(theater_id.trim()));
    read_rows(connection, customer, &filter, 0, 1)?
        .pop()
        .ok_or_else(|| {
            Error::Match(format!(
                "Theater {} isn't in the last fill run for {customer}. Run the fill again.",
                theater_id.trim()
            ))
        })
}

fn summary(
    connection: &Connection,
    catalog: &Catalog,
    exists: bool,
    definition: &FillDefinition,
) -> Result<FillCustomer> {
    let missing = definition.source.missing_tables(catalog);
    let problem = match missing.as_slice() {
        [] => None,
        [table] => Some(format!(
            "The table {table} doesn't exist. Import it again and run the fill; the counts are from the last run."
        )),
        tables => Some(format!(
            "The tables {} don't exist. Import them again and run the fill; the counts are from the last run.",
            tables.join(", ")
        )),
    };
    let mut summary = FillCustomer {
        customer: definition.name.clone(),
        source: definition.source.clone(),
        ran_at: None,
        problem,
        outdated: None,
        run_stamp: None,
        counts: FillCounts::default(),
        check: SelfCheck::default(),
    };
    if !exists {
        return Ok(summary);
    }
    let customer = definition.name.as_str();
    let mut statement = connection.prepare(&format!(
        "SELECT strftime(ran_at, '%Y-%m-%d %H:%M'), known, correct, wrong, undecided, reference_stamp, \
                source_table, CAST(ran_at AS VARCHAR), run_stamp \
         FROM {RUNS_TABLE} WHERE lower(customer) = lower(?)"
    ))?;
    let run = statement
        .query_map(params![customer], |row| {
            Ok((
            row.get::<_, String>(0)?,
            SelfCheck {
                known: count(row.get(1)?),
                correct: count(row.get(2)?),
                wrong: count(row.get(3)?),
                undecided: count(row.get(4)?),
            },
            row.get::<_, Option<String>>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, String>(7)?,
            row.get::<_, Option<String>>(8)?,
        ))
        })?
        .next()
        .transpose()?;
    let Some((ran_at, check, stamp, own_table, ran_at_exact, run_stamp)) = run else {
        return Ok(summary);
    };
    if reference_changed(connection, stamp.as_deref(), &own_table, &ran_at_exact)? {
        summary.outdated = Some(
            "The reference changed after this run, so the counts, the review, and the export are from the old \
             reference. Run the fill again."
                .to_owned(),
        );
    }
    summary.ran_at = Some(ran_at);
    summary.run_stamp = run_stamp;
    summary.check = check;
    let counts = &mut summary.counts;
    let (theaters, has_number, differs, auto, review, none, closed) = connection.query_row(
        &format!(
            "SELECT count(*), count(*) FILTER (WHERE status = 'hasNumber'), count(*) FILTER (WHERE status = 'differs'), \
                    count(*) FILTER (WHERE status = 'auto'), count(*) FILTER (WHERE status = 'review'), \
                    count(*) FILTER (WHERE status = 'none'), count(*) FILTER (WHERE status = 'closed') \
             FROM {FILL_TABLE} WHERE lower(customer) = lower(?)"
        ),
        params![customer],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?)),
    )?;
    (counts.theaters, counts.has_number, counts.differs) = (count(theaters), count(has_number), count(differs));
    (counts.auto, counts.review, counts.none) = (count(auto), count(review), count(none));
    counts.closed = count(closed);
    let (accepted, rejected, obsolete, assistant_decisions, assistant_suggestions) = connection.query_row(
        &format!(
            "SELECT count(*) FILTER (WHERE fillable AND kind = 'accept'), \
                    count(*) FILTER (WHERE fillable AND kind = 'reject'), count(*) FILTER (WHERE NOT fillable), \
                    count(*) FILTER (WHERE in_review AND decided_by = 'assistant' AND NOT confirmed AND kind <> 'suggest'), \
                    count(*) FILTER (WHERE in_review AND kind = 'suggest') \
             FROM (SELECT d.kind, d.decided_by, d.confirmed, coalesce({FILLABLE}, false) AS fillable, \
                          coalesce(f.status = 'review', false) AS in_review \
                   FROM {DECISIONS_TABLE} AS d LEFT JOIN {FILL_TABLE} AS f \
                       ON lower(f.customer) = lower(d.customer) AND f.theater_id = d.theater_id \
                   WHERE lower(d.customer) = lower(?))"
        ),
        params![customer],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
    )?;
    (counts.accepted, counts.rejected, counts.obsolete) = (count(accepted), count(rejected), count(obsolete));
    (counts.assistant_decisions, counts.assistant_suggestions) = (count(assistant_decisions), count(assistant_suggestions));
    let (assessed, assistant_assessments, obsolete_assessments) = connection.query_row(
        &format!(
            "SELECT count(*) FILTER (WHERE differs), \
                    count(*) FILTER (WHERE differs AND decided_by = 'assistant' AND NOT confirmed), \
                    count(*) FILTER (WHERE NOT differs) \
             FROM (SELECT a.decided_by, a.confirmed, coalesce(f.status = 'differs', false) AS differs \
                   FROM {ASSESSMENTS_TABLE} AS a LEFT JOIN {FILL_TABLE} AS f \
                       ON lower(f.customer) = lower(a.customer) AND f.theater_id = a.theater_id \
                   WHERE lower(a.customer) = lower(?))"
        ),
        params![customer],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    (counts.assessed, counts.assistant_assessments) = (count(assessed), count(assistant_assessments));
    counts.obsolete += count(obsolete_assessments);
    let (to_fill, to_fill_assistant) = connection.query_row(
        &format!(
            "SELECT count(*), count(*) FILTER (WHERE origin = 'assistant') \
             FROM {RESULT_VIEW} WHERE lower(customer) = lower(?)"
        ),
        params![customer],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    (counts.to_fill, counts.to_fill_assistant) = (count(to_fill), count(to_fill_assistant));
    Ok(summary)
}

/// The fill rows with their decision and assessment, as `f`, `d`, and `a`.
fn joined_tables() -> String {
    format!(
        "{FILL_TABLE} AS f \
         LEFT JOIN {DECISIONS_TABLE} AS d ON lower(d.customer) = lower(f.customer) AND d.theater_id = f.theater_id \
         LEFT JOIN {ASSESSMENTS_TABLE} AS a ON lower(a.customer) = lower(f.customer) AND a.theater_id = f.theater_id"
    )
}

fn read_rows(
    connection: &Connection,
    customer: &str,
    filter: &str,
    offset: usize,
    limit: usize,
) -> Result<Vec<FillRow>> {
    if !tables_exist(connection)? {
        return Ok(Vec::new());
    }
    let customer = customer.trim();
    let mut statement = connection.prepare(&format!(
        "SELECT f.theater_id, f.name, f.street, f.postal_code, f.city, f.current_ffa, f.status, f.reason, \
                f.proposed_ffa, f.number_in_use, d.kind, d.ffa_nr, d.decided_by, d.note, d.confirmed, \
                a.verdict, a.note, a.decided_by, a.confirmed, d.decided_at, a.decided_at \
         FROM {} \
         WHERE lower(f.customer) = lower(?){filter} \
         ORDER BY TRY_CAST(f.theater_id AS BIGINT) NULLS LAST, f.theater_id LIMIT {limit} OFFSET {offset}",
        joined_tables()
    ))?;
    let text = |value: Option<String>| value.unwrap_or_default();
    let number = |value: Option<i64>| value.and_then(|number| u32::try_from(number).ok());
    let by = |value: Option<String>| DecidedBy::parse(value.as_deref().unwrap_or_default());
    let mut rows = statement
        .query_map(params![customer], |row| {
            let decision = match row.get::<_, Option<String>>(10)?.as_deref() {
                Some("accept") => number(row.get(11)?).map(|ffa_nr| Decision::Accept { ffa_nr }),
                Some("reject") => Some(Decision::Reject),
                Some("suggest") => number(row.get(11)?).map(|ffa_nr| Decision::Suggest { ffa_nr }),
                _ => None,
            };
            let decision = match decision {
                Some(decision) => Some(Decided {
                    decision,
                    by: by(row.get(12)?),
                    note: row.get(13)?,
                    confirmed: row.get::<_, Option<bool>>(14)?.unwrap_or(true),
                    at: row.get(19)?,
                }),
                None => None,
            };
            let verdict = row.get::<_, Option<String>>(15)?;
            let assessment = match verdict.as_deref().and_then(AssessmentVerdict::parse) {
                Some(verdict) => Some(Assessment {
                    verdict,
                    note: row.get(16)?,
                    by: by(row.get(17)?),
                    confirmed: row.get::<_, Option<bool>>(18)?.unwrap_or(true),
                    at: row.get(20)?,
                }),
                None => None,
            };
            Ok(FillRow {
                theater_id: row.get(0)?,
                name: text(row.get(1)?),
                street: text(row.get(2)?),
                postal_code: text(row.get(3)?),
                city: text(row.get(4)?),
                current_ffa: number(row.get(5)?),
                status: FillStatus::parse(&row.get::<_, String>(6)?),
                reason: row.get(7)?,
                proposed_ffa: number(row.get(8)?),
                number_in_use: row.get(9)?,
                number_holders: Vec::new(),
                decision,
                assessment,
                candidates: Vec::new(),
                reference_holders: Vec::new(),
            })
        })?
        .collect::<duckdb::Result<Vec<_>>>()?;
    if rows.is_empty() {
        return Ok(rows);
    }
    let positions: HashMap<String, usize> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| (row.theater_id.clone(), index))
        .collect();
    let proposed: HashSet<u32> = rows.iter().filter_map(|row| row.proposed_ffa).collect();
    if !proposed.is_empty() {
        let numbers: Vec<String> = proposed.iter().map(u32::to_string).collect();
        let mut statement = connection.prepare(&format!(
            "SELECT current_ffa, theater_id FROM {FILL_TABLE} \
             WHERE lower(customer) = lower(?) AND current_ffa IN ({}) \
             ORDER BY TRY_CAST(theater_id AS BIGINT) NULLS LAST, theater_id",
            numbers.join(", ")
        ))?;
        let mut holders: HashMap<u32, Vec<String>> = HashMap::new();
        for holder in statement.query_map(params![customer], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))? {
            let (ffa, theater_id) = holder?;
            if let Some(ffa) = number(Some(ffa)) {
                holders.entry(ffa).or_default().push(theater_id);
            }
        }
        for row in &mut rows {
            if let Some(ids) = row.proposed_ffa.and_then(|number| holders.get(&number)) {
                row.number_holders = ids.iter().filter(|id| **id != row.theater_id).cloned().collect();
            }
        }
    }
    let ids: Vec<String> = rows.iter().map(|row| quote_literal(&row.theater_id)).collect();
    let mut statement = connection.prepare(&format!(
        "SELECT theater_id, ffa_nr, verdict, score, number_status, ref_source, ref_id, ref_name, ref_street, \
                ref_postal_code, ref_city \
         FROM {CANDIDATES_TABLE} WHERE lower(customer) = lower(?) AND theater_id IN ({}) ORDER BY theater_id, rank",
        ids.join(", ")
    ))?;
    let candidates = statement.query_map(params![customer], |row| {
        Ok((
            row.get::<_, String>(0)?,
            FillCandidate {
                ffa_nr: number(row.get(1)?).unwrap_or_default(),
                verdict: row.get(2)?,
                score: row.get(3)?,
                number_status: row.get(4)?,
                source: text(row.get(5)?),
                id: text(row.get(6)?),
                name: text(row.get(7)?),
                street: text(row.get(8)?),
                postal_code: text(row.get(9)?),
                city: text(row.get(10)?),
            },
        ))
    })?;
    for candidate in candidates {
        let (theater_id, candidate) = candidate?;
        if let Some(&index) = positions.get(&theater_id) {
            rows[index].candidates.push(candidate);
        }
    }
    add_reference_holders(connection, customer, &mut rows)?;
    Ok(rows)
}

/// Fills in `reference_holders` of the `differs` rows that have a number.
fn add_reference_holders(connection: &Connection, customer: &str, rows: &mut [FillRow]) -> Result<()> {
    let numbers: HashSet<u32> = rows
        .iter()
        .filter(|row| row.status == FillStatus::Differs)
        .filter_map(|row| row.current_ffa)
        .collect();
    if numbers.is_empty() {
        return Ok(());
    }
    let reference_tables: i64 = connection.query_row(
        "SELECT count(*) FROM duckdb_tables() WHERE database_name = current_database() AND schema_name = 'main' \
         AND table_name IN (?, ?)",
        params![REFERENCE_TABLE, SOURCES_TABLE],
        |row| row.get(0),
    )?;
    if reference_tables < 2 {
        return Ok(());
    }
    let numbers: Vec<String> = numbers.iter().map(u32::to_string).collect();
    let mut statement = connection.prepare(&format!(
        "SELECT r.ffa_nr, r.source, r.source_id, r.name, r.street, r.postal_code, r.city \
         FROM {REFERENCE_TABLE} AS r LEFT JOIN {SOURCES_TABLE} AS s ON lower(s.source) = lower(r.source) \
         WHERE r.ffa_nr IN ({}) \
           AND lower(r.source_table) NOT IN (SELECT lower(source_table) FROM {RUNS_TABLE} WHERE lower(customer) = lower(?)) \
         ORDER BY s.position NULLS LAST, r.rowid",
        numbers.join(", ")
    ))?;
    let holders = statement.query_map(params![customer], |row| {
        let text = |index: usize| -> duckdb::Result<String> { Ok(row.get::<_, Option<String>>(index)?.unwrap_or_default()) };
        let number: i64 = row.get(0)?;
        Ok((
            number,
            IssueSide {
                source: text(1)?,
                id: text(2)?,
                name: text(3)?,
                street: text(4)?,
                postal_code: text(5)?,
                city: text(6)?,
                ffa: number.to_string(),
            },
        ))
    })?;
    let mut by_number: HashMap<i64, Vec<IssueSide>> = HashMap::new();
    for holder in holders {
        let (number, side) = holder?;
        by_number.entry(number).or_default().push(side);
    }
    for row in rows.iter_mut().filter(|row| row.status == FillStatus::Differs) {
        if let Some(sides) = row.current_ffa.and_then(|number| by_number.get(&i64::from(number))) {
            row.reference_holders = sides.clone();
        }
    }
    Ok(())
}

/// True for a name with `geschlossen`, `geschl.`, or `closed` as a word of its own, as VS users
/// mark a dead theater.
pub(crate) fn name_says_closed(name: &str) -> bool {
    let lower = name.to_lowercase();
    ["geschlossen", "geschl", "closed"].iter().any(|marker| {
        lower.match_indices(*marker).any(|(index, found)| {
            let before = lower[..index].chars().next_back();
            let after = lower[index + found.len()..].chars().next();
            !before.is_some_and(char::is_alphabetic) && !after.is_some_and(char::is_alphabetic)
        })
    })
}

/// The customer's theaters, once per ID; rows without an ID can't be decided on and are skipped.
/// `closed_sql` selects the IDs the customer flags as closed.
fn read_theaters(connection: &Connection, sql: &str, closed_sql: Option<&str>) -> Result<Vec<Theater>> {
    let mut flagged: HashSet<String> = HashSet::new();
    if let Some(closed_sql) = closed_sql {
        let mut statement = connection.prepare(closed_sql)?;
        let ids = statement.query_map([], |row| row.get::<_, Option<String>>(0))?;
        for id in ids {
            if let Some(id) = id? {
                flagged.insert(id);
            }
        }
    }
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, Option<String>>(5)?,
        ))
    })?;
    let mut seen = HashSet::new();
    let mut theaters = Vec::new();
    for row in rows {
        let (id, name, street, postal_code, city, ffa) = row?;
        let Some(id) = id else { continue };
        if !seen.insert(id.clone()) {
            continue;
        }
        let key = PlaceKey::new(&Place {
            name: name.as_deref().unwrap_or_default(),
            street: street.as_deref().unwrap_or_default(),
            postal_code: postal_code.as_deref().unwrap_or_default(),
            city: city.as_deref().unwrap_or_default(),
        });
        let raw_ffa = ffa.unwrap_or_default();
        let closed = if flagged.contains(&id) {
            Some(CLOSED_BY_FLAG)
        } else if name.as_deref().is_some_and(name_says_closed) {
            Some(CLOSED_BY_NAME)
        } else {
            None
        };
        theaters.push(Theater {
            id,
            closed,
            name,
            street,
            postal_code,
            city,
            ffa: ffa_number(&raw_ffa),
            raw_ffa,
            key,
        });
    }
    Ok(theaters)
}

/// The reference rows that a fill of `own_table` reads, as a filter on `r`.
const NOT_OWN: &str = "lower(r.source_table) <> lower(?)";

/// What a fill of `own_table` reads from the reference, as one value: it changes when a row
/// that the fill reads, or the status of its number, changes. None without a reference.
pub(crate) fn reference_stamp(connection: &Connection, own_table: &str) -> Result<Option<String>> {
    if !reference_tables_exist(connection)? {
        return Ok(None);
    }
    Ok(connection.query_row(
        &format!(
            "SELECT CAST(count(*) AS VARCHAR) || ':' || CAST(coalesce(sum(CAST(hash(r.source, r.source_id, r.ffa_nr, \
                 r.name, r.street, r.postal_code, r.city, coalesce(n.status, 'single')) AS HUGEINT)), 0) AS VARCHAR) \
             FROM {REFERENCE_TABLE} AS r LEFT JOIN {NUMBERS_TABLE} AS n ON n.ffa_nr = r.ffa_nr \
             WHERE {NOT_OWN}"
        ),
        params![own_table],
        |row| row.get(0),
    )?)
}

/// True when the reference isn't what the run read. A run of an older version has no stamp;
/// for it, a source that was loaded after the run counts as a change.
fn reference_changed(connection: &Connection, stamp: Option<&str>, own_table: &str, ran_at: &str) -> Result<bool> {
    if !reference_tables_exist(connection)? {
        return Ok(false);
    }
    match stamp {
        Some(stamp) => Ok(reference_stamp(connection, own_table)?.as_deref() != Some(stamp)),
        None => Ok(connection.query_row(
            &format!("SELECT count(*) > 0 FROM {SOURCES_TABLE} WHERE loaded_at > CAST(? AS TIMESTAMP)"),
            params![ran_at],
            |row| row.get(0),
        )?),
    }
}

fn reference_tables_exist(connection: &Connection) -> Result<bool> {
    let count: i64 = connection.query_row(
        "SELECT count(*) FROM duckdb_tables() \
         WHERE database_name = current_database() AND schema_name = 'main' AND table_name IN (?, ?, ?, ?)",
        params![REFERENCE_TABLE, NUMBERS_TABLE, SOURCES_TABLE, ISSUES_TABLE],
        |row| row.get(0),
    )?;
    Ok(count == 4)
}

/// The numbers that an open difference between two reference rows involves, neither row
/// from `own_table`.
fn disputed_elsewhere(connection: &Connection, own_table: &str) -> Result<HashSet<i64>> {
    let own = |side: &str| {
        format!(
            "EXISTS (SELECT 1 FROM {REFERENCE_TABLE} AS r \
                     WHERE lower(r.source) = lower(i.source_{side}) AND coalesce(r.source_id, '') = coalesce(i.id_{side}, '') \
                       AND r.ffa_nr = TRY_CAST(i.ffa_{side} AS INTEGER) AND lower(r.source_table) = lower(?))"
        )
    };
    let mut statement = connection.prepare(&format!(
        "SELECT DISTINCT unnest([TRY_CAST(i.ffa_a AS BIGINT), TRY_CAST(i.ffa_b AS BIGINT)]) \
         FROM {ISSUES_TABLE} AS i \
         WHERE i.source_b IS NOT NULL AND NOT {} AND NOT {}",
        own("a"),
        own("b")
    ))?;
    let numbers = statement.query_map(params![own_table, own_table], |row| row.get::<_, Option<i64>>(0))?;
    let mut disputed = HashSet::new();
    for number in numbers {
        disputed.extend(number?);
    }
    Ok(disputed)
}

/// The reference rows except those read from `own_table`, sources in their order.
fn read_references(connection: &Connection, own_table: &str) -> Result<Vec<Reference>> {
    let total: i64 = if reference_tables_exist(connection)? {
        connection.query_row(&format!("SELECT count(*) FROM {REFERENCE_TABLE}"), [], |row| row.get(0))?
    } else {
        0
    };
    if total == 0 {
        return Err(Error::Match(
            "The reference is empty. Add a reference source, such as SHARC, before you run the fill.".to_owned(),
        ));
    }
    let mut statement = connection.prepare(&format!(
        "SELECT r.source, r.source_id, r.ffa_nr, r.name, r.street, r.postal_code, r.city, coalesce(n.status, 'single') \
         FROM {REFERENCE_TABLE} AS r \
             LEFT JOIN {SOURCES_TABLE} AS s ON lower(s.source) = lower(r.source) \
             LEFT JOIN {NUMBERS_TABLE} AS n ON n.ffa_nr = r.ffa_nr \
         WHERE {NOT_OWN} \
         ORDER BY s.position NULLS LAST, r.rowid"
    ))?;
    let disputed_elsewhere = disputed_elsewhere(connection, own_table)?;
    let rows = statement.query_map(params![own_table], |row| {
        let text = |index: usize| -> duckdb::Result<String> {
            Ok(row.get::<_, Option<String>>(index)?.unwrap_or_default())
        };
        let number: i64 = row.get(2)?;
        Ok((
            IssueSide {
                source: text(0)?,
                id: text(1)?,
                ffa: number.to_string(),
                name: text(3)?,
                street: text(4)?,
                postal_code: text(5)?,
                city: text(6)?,
            },
            number,
            text(7)?,
        ))
    })?;
    let mut references = Vec::new();
    for row in rows {
        let (side, number, status) = row?;
        let key = PlaceKey::new(&Place {
            name: &side.name,
            street: &side.street,
            postal_code: &side.postal_code,
            city: &side.city,
        });
        references.push(Reference {
            number: u32::try_from(number).unwrap_or_default(),
            disputed_elsewhere: disputed_elsewhere.contains(&number),
            side,
            status,
            key,
        });
    }
    if references.is_empty() {
        return Err(Error::Match(format!(
            "The reference holds only the theaters of {own_table}, the customer's own table. Add another \
             reference source, such as SHARC, before you run the fill."
        )));
    }
    Ok(references)
}

/// The status of every theater, in the order of `theaters`, and the self-check.
fn judge(theaters: &[Theater], references: &[Reference]) -> (Vec<Judged>, SelfCheck) {
    let mut by_block: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_number: HashMap<u32, Vec<usize>> = HashMap::new();
    for (index, reference) in references.iter().enumerate() {
        for block in reference.key.blocks() {
            by_block.entry(block).or_default().push(index);
        }
        by_number.entry(reference.number).or_default().push(index);
    }
    let mut held: HashMap<u32, Vec<&str>> = HashMap::new();
    for theater in theaters {
        if let FfaValue::Number(number) = theater.ffa {
            held.entry(number).or_default().push(&theater.id);
        }
    }

    let mut check = SelfCheck::default();
    let mut judged: Vec<Judged> = Vec::with_capacity(theaters.len());
    for theater in theaters {
        if let Some(reason) = theater.closed {
            judged.push(Judged {
                status: FillStatus::Closed,
                reason: Some(reason.to_owned()),
                proposed: None,
                number_in_use: false,
                candidates: Vec::new(),
            });
            continue;
        }
        let candidates = find_candidates(theater, references, &by_block);
        let mut row = Judged {
            status: FillStatus::None,
            reason: None,
            proposed: None,
            number_in_use: false,
            candidates,
        };
        match theater.ffa {
            FfaValue::Number(number) => {
                check.known += 1;
                match auto_rules(theater, &row.candidates, references, |reference| reference.disputed_elsewhere) {
                    Ok(candidate) if candidate.number == number => check.correct += 1,
                    Ok(_) => check.wrong += 1,
                    Err(_) => check.undecided += 1,
                }
                row.reason = difference(theater, number, &row.candidates, references, &by_number);
                row.status = if row.reason.is_some() { FillStatus::Differs } else { FillStatus::HasNumber };
            }
            FfaValue::Invalid => {
                row.status = FillStatus::Differs;
                row.reason = Some(format!(
                    "The customer has \"{}\" as the FFA number, which isn't a number; correct it in the customer's data.",
                    theater.raw_ffa
                ));
            }
            FfaValue::None if row.candidates.is_empty() => {}
            FfaValue::None => {
                let disputed = |reference: &Reference| reference.status == "disputed";
                match first_rules(&row.candidates, references, disputed) {
                    Ok(candidate) => {
                        row.proposed = Some(candidate.number);
                        match (held.get(&candidate.number), number_fits(theater, candidate.number)) {
                            (Some(others), _) => {
                                let others = others.iter().map(|id| id.to_string()).collect();
                                review(&mut row, Failure::InUse(others), references);
                            }
                            (None, Err(failure)) => review(&mut row, failure, references),
                            (None, Ok(())) => row.status = FillStatus::Auto,
                        }
                    }
                    Err(failure) => {
                        row.proposed = Some(row.candidates[0].number);
                        review(&mut row, failure, references);
                    }
                }
            }
        }
        judged.push(row);
    }

    let mut planned: HashMap<u32, Vec<usize>> = HashMap::new();
    for (index, row) in judged.iter().enumerate() {
        if let (FillStatus::Auto, Some(number)) = (row.status, row.proposed) {
            planned.entry(number).or_default().push(index);
        }
    }
    for indices in planned.values().filter(|indices| indices.len() > 1) {
        for &index in indices {
            let others = indices
                .iter()
                .filter(|&&other| other != index)
                .map(|&other| theaters[other].id.clone())
                .collect();
            review(&mut judged[index], Failure::WouldGet(others), references);
        }
    }
    for row in &mut judged {
        row.number_in_use = row.status == FillStatus::Review
            && row.proposed.is_some_and(|number| held.contains_key(&number));
    }
    (judged, check)
}

/// The reference rows that share a block with the theater and don't compare `Different`,
/// the best pair per number, best first.
fn find_candidates(
    theater: &Theater,
    references: &[Reference],
    by_block: &HashMap<String, Vec<usize>>,
) -> Vec<Candidate> {
    let mut seen = HashSet::new();
    let mut best: HashMap<u32, Candidate> = HashMap::new();
    for block in theater.key.blocks() {
        for &index in by_block.get(&block).into_iter().flatten() {
            if !seen.insert(index) {
                continue;
            }
            let reference = &references[index];
            let comparison = compare(&theater.key, &reference.key);
            if comparison.verdict == Verdict::Different {
                continue;
            }
            let candidate = Candidate {
                reference: index,
                number: reference.number,
                verdict: comparison.verdict,
                score: comparison.score,
            };
            let kept = best.entry(reference.number).or_insert(candidate);
            if ranking(&candidate, kept).is_lt() {
                *kept = candidate;
            }
        }
    }
    let mut candidates: Vec<Candidate> = best.into_values().collect();
    candidates.sort_by(ranking);
    candidates
}

/// `Same` before `SameAddress` before `SameName`, then the higher score, then source order.
fn ranking(a: &Candidate, b: &Candidate) -> std::cmp::Ordering {
    verdict_rank(a.verdict)
        .cmp(&verdict_rank(b.verdict))
        .then(b.score.total_cmp(&a.score))
        .then(a.reference.cmp(&b.reference))
}

fn verdict_rank(verdict: Verdict) -> u8 {
    match verdict {
        Verdict::Same => 0,
        Verdict::SameAddress => 1,
        Verdict::SameName => 2,
        Verdict::Different => 3,
    }
}

fn verdict_name(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Same => "same",
        Verdict::SameAddress => "sameAddress",
        Verdict::SameName => "sameName",
        Verdict::Different => "different",
    }
}

/// The rules of `auto` that don't look at the customer's other theaters: [`first_rules`], and
/// a number that fits the theater.
fn auto_rules(
    theater: &Theater,
    candidates: &[Candidate],
    references: &[Reference],
    disputed: impl Fn(&Reference) -> bool,
) -> std::result::Result<Candidate, Failure> {
    let candidate = first_rules(candidates, references, disputed)?;
    number_fits(theater, candidate.number)?;
    Ok(candidate)
}

/// An FFA number has 4 digits, or 7 for an open-air or drive-in venue. A number of another
/// length is a typo or a hall's number, and a 7-digit one on a theater whose name doesn't say
/// open air is likely the open-air event of a regular cinema: a person decides both.
fn number_fits(theater: &Theater, number: u32) -> std::result::Result<(), Failure> {
    match number.to_string().len() {
        4 => Ok(()),
        7 if theater.name.as_deref().is_some_and(name_says_open_air) => Ok(()),
        7 => Err(Failure::OpenAirNumber),
        _ => Err(Failure::UnusualNumber),
    }
}

/// True when the name says open-air or drive-in venue: `Open Air`, `OA` as a word, `Freiluft`,
/// `Autokino`, or a summer event such as `Kinosommer` and `Filmnächte`.
pub(crate) fn name_says_open_air(name: &str) -> bool {
    const MARKERS: [&str; 12] = [
        "open air", "openair", "freiluft", "freilicht", "autokino", "drive in", "sommer", "filmnächte", "filmnaechte",
        "filmnacht", "wanderkino", "mondschein",
    ];
    let words: Vec<String> = name
        .to_lowercase()
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    let spaced = words.join(" ");
    MARKERS.iter().any(|marker| spaced.contains(marker)) || words.iter().any(|word| word == "oa")
}

/// Rules 1 to 3 of `auto`: the only candidate that compares `Same`, unless its number is
/// `disputed`. Another cinema at the same address doesn't count against it: the name tells the
/// cinemas of one building apart (`EM` and `Gloria`, Bolzstr. 4).
fn first_rules(
    candidates: &[Candidate],
    references: &[Reference],
    disputed: impl Fn(&Reference) -> bool,
) -> std::result::Result<Candidate, Failure> {
    let same: Vec<&Candidate> = candidates
        .iter()
        .filter(|candidate| candidate.verdict == Verdict::Same)
        .collect();
    match same.as_slice() {
        [only] if disputed(&references[only.reference]) => Err(Failure::Disputed),
        [only] => Ok(**only),
        [] if candidates.iter().any(|candidate| candidate.verdict == Verdict::SameAddress) => {
            Err(Failure::OtherAtAddress)
        }
        [] => Err(Failure::OnlyName),
        _ => Err(Failure::Several),
    }
}

fn review(row: &mut Judged, failure: Failure, references: &[Reference]) {
    let holder = |candidate: &Candidate| {
        let reference = &references[candidate.reference];
        format!(
            "{} has {} for {}",
            reference.side.source,
            reference.number,
            describe(&reference.side)
        )
    };
    let proposed = row
        .candidates
        .iter()
        .find(|candidate| Some(candidate.number) == row.proposed)
        .unwrap_or(&row.candidates[0]);
    let theaters = |ids: &[String], one: &str, several: &str| match ids {
        [id] => format!("theater {id} {one}"),
        ids => format!("theaters {} {several}", ids.join(", ")),
    };
    let reason = match failure {
        Failure::OtherAtAddress => format!(
            "{}, another cinema at the same address. Check whether it's this theater.",
            holder(&row.candidates[0])
        ),
        Failure::OnlyName => format!(
            "{}; only the name agrees, the address doesn't. Check whether the theater moved.",
            holder(&row.candidates[0])
        ),
        Failure::Several => {
            let same: Vec<String> = row
                .candidates
                .iter()
                .filter(|candidate| candidate.verdict == Verdict::Same)
                .map(&holder)
                .collect();
            format!("Several cinemas match: {}. Choose one.", same.join("; "))
        }
        Failure::Disputed => format!(
            "{}, but the reference disputes the number. Check its issues in the reference.",
            holder(proposed)
        ),
        Failure::UnusualNumber => format!(
            "{}, but an FFA number has 4 digits, or 7 for an open-air venue. Check the number before you accept it.",
            holder(proposed)
        ),
        Failure::OpenAirNumber => format!(
            "{}, the 7-digit number of an open-air or drive-in venue, and the theater's name doesn't say it is one. \
             Check whether it's the open-air venue or the regular cinema.",
            holder(proposed)
        ),
        Failure::InUse(ids) => format!(
            "{}, but {}.",
            holder(proposed),
            theaters(&ids, "already has it", "already have it")
        ),
        Failure::WouldGet(ids) => format!(
            "{}, but {}.",
            holder(proposed),
            theaters(&ids, "would get it as well", "would get it as well")
        ),
    };
    row.status = FillStatus::Review;
    row.reason = Some(reason);
}

/// Why a theater's number disagrees with the reference, or None when nothing speaks against it.
fn difference(
    theater: &Theater,
    number: u32,
    candidates: &[Candidate],
    references: &[Reference],
    by_number: &HashMap<u32, Vec<usize>>,
) -> Option<String> {
    if let Some(candidate) = candidates
        .iter()
        .find(|candidate| candidate.verdict == Verdict::Same && candidate.number != number)
    {
        let side = &references[candidate.reference].side;
        return Some(format!(
            "{} has {} for {}, which looks like the same cinema; the customer has {number}.",
            side.source,
            candidate.number,
            describe(side)
        ));
    }
    let holders = by_number.get(&number)?;
    // A holder of the same name elsewhere is the operator's or a postal address: the numbers agree.
    let all_others = holders.iter().all(|&index| {
        let comparison = compare(&theater.key, &references[index].key);
        comparison.verdict == Verdict::Different && !comparison.names_agree()
    });
    if !all_others {
        return None;
    }
    let others: Vec<String> = holders
        .iter()
        .map(|&index| {
            let side = &references[index].side;
            format!("{} has it for {}", side.source, describe(side))
        })
        .collect();
    Some(format!(
        "The customer has {number}, but the reference has it only for other cinemas: {}.",
        others.join("; ")
    ))
}

/// Writes the customer's decisions and assessments into their tables, replacing the old rows.
fn write_decisions(connection: &Connection, definition: &FillDefinition) -> Result<()> {
    for table in [DECISIONS_TABLE, ASSESSMENTS_TABLE] {
        connection.execute(
            &format!("DELETE FROM {table} WHERE lower(customer) = lower(?)"),
            params![definition.name],
        )?;
    }
    insert_rows(
        connection,
        DECISIONS_TABLE,
        definition.decisions.iter().map(|(theater_id, decided)| {
            let (kind, number) = match decided.decision {
                Decision::Accept { ffa_nr } => ("accept", Some(ffa_nr)),
                Decision::Reject => ("reject", None),
                Decision::Suggest { ffa_nr } => ("suggest", Some(ffa_nr)),
            };
            vec![
                literal(Some(&definition.name)),
                literal(Some(theater_id)),
                literal(Some(kind)),
                number_sql(number),
                literal(Some(decided.by.as_str())),
                literal(decided.note.as_deref()),
                decided.confirmed.to_string(),
                literal(decided.at.as_deref()),
            ]
        }),
    )?;
    insert_rows(
        connection,
        ASSESSMENTS_TABLE,
        definition.assessments.iter().map(|(theater_id, assessment)| {
            vec![
                literal(Some(&definition.name)),
                literal(Some(theater_id)),
                literal(Some(assessment.verdict.as_str())),
                literal(assessment.note.as_deref()),
                literal(Some(assessment.by.as_str())),
                assessment.confirmed.to_string(),
                literal(assessment.at.as_deref()),
            ]
        }),
    )
}

fn number_sql(number: Option<u32>) -> String {
    number.map_or("NULL".to_owned(), |number| number.to_string())
}

/// True when every fill table exists in its current shape.
pub(crate) fn tables_exist(connection: &Connection) -> Result<bool> {
    let count: i64 = connection.query_row(
        "SELECT count(*) FROM duckdb_tables() \
         WHERE database_name = current_database() AND schema_name = 'main' AND table_name IN (?, ?, ?, ?, ?)",
        params![FILL_TABLE, CANDIDATES_TABLE, DECISIONS_TABLE, ASSESSMENTS_TABLE, RUNS_TABLE],
        |row| row.get(0),
    )?;
    Ok(count == 5
        && has_column(connection, DECISIONS_TABLE, "confirmed")?
        && has_column(connection, DECISIONS_TABLE, "decided_at")?
        && has_column(connection, ASSESSMENTS_TABLE, "decided_at")?
        && has_column(connection, RUNS_TABLE, "reference_stamp")?
        && has_column(connection, RUNS_TABLE, "run_stamp")?)
}

/// True when the tables of the first version exist, whatever their shape.
fn first_tables_exist(connection: &Connection) -> Result<bool> {
    let count: i64 = connection.query_row(
        "SELECT count(*) FROM duckdb_tables() \
         WHERE database_name = current_database() AND schema_name = 'main' AND table_name IN (?, ?, ?, ?)",
        params![FILL_TABLE, CANDIDATES_TABLE, DECISIONS_TABLE, RUNS_TABLE],
        |row| row.get(0),
    )?;
    Ok(count == 4)
}

fn has_column(connection: &Connection, table: &str, column: &str) -> Result<bool> {
    let count: i64 = connection.query_row(
        "SELECT count(*) FROM duckdb_columns() \
         WHERE database_name = current_database() AND schema_name = 'main' AND table_name = ? AND column_name = ?",
        params![table, column],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

fn view_exists(connection: &Connection, view: &str) -> Result<bool> {
    let count: i64 = connection.query_row(
        "SELECT count(*) FROM duckdb_views() \
         WHERE database_name = current_database() AND schema_name = 'main' AND view_name = ?",
        params![view],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

/// `ran_at` is UTC, as elsewhere. A decisions table of an older version gets the later
/// columns, whose defaults describe its rows: a person's confirmed decisions. The view holds
/// the `auto` rows without a `reject` and the accepted theaters, and never a theater that has
/// a number, whatever the decisions say; `origin` is `assistant` until a person confirms.
pub(crate) fn ensure_tables(connection: &Connection) -> Result<()> {
    connection.execute_batch(&format!(
        "CREATE TABLE IF NOT EXISTS {FILL_TABLE} ( \
             customer VARCHAR NOT NULL, theater_id VARCHAR NOT NULL, name VARCHAR, street VARCHAR, \
             postal_code VARCHAR, city VARCHAR, current_ffa INTEGER, status VARCHAR NOT NULL, reason VARCHAR, \
             proposed_ffa INTEGER, number_in_use BOOLEAN NOT NULL, ran_at TIMESTAMP NOT NULL); \
         CREATE TABLE IF NOT EXISTS {CANDIDATES_TABLE} ( \
             customer VARCHAR NOT NULL, theater_id VARCHAR NOT NULL, rank INTEGER NOT NULL, ffa_nr INTEGER NOT NULL, \
             verdict VARCHAR NOT NULL, score DOUBLE NOT NULL, number_status VARCHAR NOT NULL, ref_source VARCHAR, \
             ref_id VARCHAR, ref_name VARCHAR, ref_street VARCHAR, ref_postal_code VARCHAR, ref_city VARCHAR); \
         CREATE TABLE IF NOT EXISTS {DECISIONS_TABLE} ( \
             customer VARCHAR NOT NULL, theater_id VARCHAR NOT NULL, kind VARCHAR NOT NULL, ffa_nr INTEGER, \
             decided_by VARCHAR DEFAULT 'person', note VARCHAR, confirmed BOOLEAN DEFAULT true, decided_at VARCHAR); \
         CREATE TABLE IF NOT EXISTS {ASSESSMENTS_TABLE} ( \
             customer VARCHAR NOT NULL, theater_id VARCHAR NOT NULL, verdict VARCHAR NOT NULL, note VARCHAR, \
             decided_by VARCHAR NOT NULL, confirmed BOOLEAN NOT NULL, decided_at VARCHAR); \
         CREATE TABLE IF NOT EXISTS {RUNS_TABLE} ( \
             customer VARCHAR NOT NULL, source_table VARCHAR NOT NULL, ran_at TIMESTAMP NOT NULL, \
             known BIGINT NOT NULL, correct BIGINT NOT NULL, wrong BIGINT NOT NULL, undecided BIGINT NOT NULL, \
             reference_stamp VARCHAR, run_stamp VARCHAR);"
    ))?;
    for column in ["reference_stamp", "run_stamp"] {
        if !has_column(connection, RUNS_TABLE, column)? {
            connection.execute_batch(&format!("ALTER TABLE {RUNS_TABLE} ADD COLUMN {column} VARCHAR;"))?;
        }
    }
    let mut missing = Vec::new();
    for (column, definition) in LATER_DECISION_COLUMNS {
        if !has_column(connection, DECISIONS_TABLE, column)? {
            missing.push(format!("ALTER TABLE {DECISIONS_TABLE} ADD COLUMN {column} {definition};"));
        }
    }
    if !has_column(connection, ASSESSMENTS_TABLE, "decided_at")? {
        missing.push(format!("ALTER TABLE {ASSESSMENTS_TABLE} ADD COLUMN decided_at VARCHAR;"));
    }
    if !missing.is_empty() {
        // The views read the tables; they are created again below.
        connection.execute_batch(&format!(
            "DROP VIEW IF EXISTS {RESULT_VIEW}; DROP VIEW IF EXISTS {CONFLICTS_VIEW}; {}",
            missing.join(" ")
        ))?;
    }
    connection.execute_batch(&format!(
        "CREATE OR REPLACE VIEW {RESULT_VIEW} AS \
         SELECT f.customer, f.theater_id, \
                CASE WHEN d.kind = 'accept' THEN d.ffa_nr ELSE f.proposed_ffa END AS ffa_nr, \
                CASE WHEN d.kind = 'accept' AND d.decided_by = 'assistant' AND NOT d.confirmed THEN 'assistant' \
                     WHEN d.kind = 'accept' THEN 'manual' ELSE 'auto' END AS origin \
         FROM {FILL_TABLE} AS f LEFT JOIN {DECISIONS_TABLE} AS d \
             ON lower(d.customer) = lower(f.customer) AND d.theater_id = f.theater_id \
         WHERE {FILLABLE} \
           AND (d.kind = 'accept' AND d.ffa_nr > 0 OR f.status = 'auto' AND d.kind IS NULL AND f.proposed_ffa > 0) \
         ORDER BY f.customer, TRY_CAST(f.theater_id AS BIGINT) NULLS LAST, f.theater_id;"
    ))?;
    // The reference cinema is the one `difference` names: the best `same` candidate with another
    // number. A theater whose number the reference has only for other cinemas has none.
    connection.execute_batch(&format!(
        "CREATE OR REPLACE VIEW {CONFLICTS_VIEW} AS \
         WITH chosen AS ( \
             SELECT c.* FROM {CANDIDATES_TABLE} AS c JOIN {FILL_TABLE} AS f \
                 ON lower(f.customer) = lower(c.customer) AND f.theater_id = c.theater_id \
             WHERE f.status = 'differs' AND c.verdict = 'same' AND c.ffa_nr IS DISTINCT FROM f.current_ffa \
             QUALIFY row_number() OVER (PARTITION BY lower(c.customer), c.theater_id ORDER BY c.rank) = 1) \
         SELECT f.customer, f.theater_id, f.name, f.street, f.postal_code, f.city, f.current_ffa AS their_ffa, \
                c.ffa_nr AS reference_ffa, c.ref_source AS reference_source, c.ref_id AS reference_id, \
                c.ref_name AS reference_name, c.ref_street AS reference_street, \
                c.ref_postal_code AS reference_postal_code, c.ref_city AS reference_city, c.verdict AS \"match\", \
                c.number_status, f.reason, a.verdict AS assessment, a.note AS assessment_note, \
                a.decided_by AS assessed_by, a.confirmed AS assessment_confirmed \
         FROM {FILL_TABLE} AS f \
             LEFT JOIN chosen AS c ON lower(c.customer) = lower(f.customer) AND c.theater_id = f.theater_id \
             LEFT JOIN {ASSESSMENTS_TABLE} AS a ON lower(a.customer) = lower(f.customer) AND a.theater_id = f.theater_id \
         WHERE f.status = 'differs' \
         ORDER BY f.customer, TRY_CAST(f.theater_id AS BIGINT) NULLS LAST, f.theater_id;"
    ))?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::reference::{self, ReferenceSource, ReferenceStore};
    use crate::theater_source::FlatColumns;

    pub(crate) const TABLES: &str = "CREATE TABLE sharc_kino (\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, \"Straße\" VARCHAR, \
            Stadt VARCHAR, \"FFA ID\" VARCHAR); \
         INSERT INTO sharc_kino VALUES \
             (1, 'Scala', 'Klosterstr. 5', 'Warendorf', '1004'), \
             (2, 'EM', 'Bolzstr. 4', 'Stuttgart', '2001'), \
             (3, 'Gloria', 'Bolzstr. 4', 'Stuttgart', '2002'), \
             (4, 'Ring', 'Spitalgraben 2', 'Amberg', '4001'), \
             (5, 'Capitol', 'Marktstr. 1', 'Ulm', '3001'), \
             (6, 'Capitol Ulm', 'Marktstraße 1', 'Ulm', '3002'), \
             (7, 'Lichtblick', 'Süderstr. 22', 'Heide', '5001'), \
             (8, 'Rex', 'Hauptstr. 1', 'Bonn', '5001'), \
             (9, 'Capitol', 'Biegenstr. 8', 'Marburg', '6001'), \
             (10, 'Filmhaus', 'Mainzer Str. 8', 'Saarbrücken', '7001'), \
             (11, 'Kinocenter', 'Bleichstr. 40', 'Gernsbach', '8001'), \
             (12, 'Linden-Theater', 'Lindenstr. 16', 'Frechen', '1513'); \
         CREATE TABLE tobis_Theater (TheaterID INTEGER, Theater VARCHAR, AdresseID INTEGER, FFANr INTEGER); \
         INSERT INTO tobis_Theater VALUES \
             (101, 'Scala-Studio Filmtheater', 1, 0), (102, 'EM', 2, 0), (103, 'Atelier', 2, 0), \
             (104, 'Ring Theater', 3, 0), (105, 'Capitol', 4, 0), (106, 'Lichtblick', 5, 0), \
             (107, 'Capitol', 6, 0), (108, 'Cineplex', 7, 6001), (109, 'Filmhaus', 8, 0), \
             (110, 'Filmhaus Saarbrücken', 8, 0), (111, 'Open Air', 0, 0), (112, 'Kinocenter Gernsbach', 9, 8001), \
             (113, 'Linden-Theater', 10, 15130), (114, 'Schauburg', 11, 9001), (115, 'Schauburg', 11, 0); \
         CREATE TABLE tobis_Adresse (AdresseID INTEGER, Strasse VARCHAR, PLZ VARCHAR, OrtID INTEGER); \
         INSERT INTO tobis_Adresse VALUES (0, '<ohne>', '', 0), (1, 'Klosterstraße 5', '48231', 1), \
             (2, 'Bolzstr. 4', '70173', 2), (3, 'Hörmannstr. 10', '92224', 3), (4, 'Marktstr. 1', '89073', 4), \
             (5, 'Süderstraße 22', '25746', 5), (6, 'Biegenstr. 8', '35037', 6), (7, 'Deutschhausstr. 32', '35037', 6), \
             (8, 'Mainzer Straße 8', '66111', 7), (9, 'Bleichstraße 40', '76593', 8), (10, 'Lindenstraße 16', '50226', 9), \
             (11, 'Holtenauer Str. 162', '24105', 10); \
         CREATE TABLE tobis_Ort (OrtID INTEGER, Ort VARCHAR); \
         INSERT INTO tobis_Ort VALUES (0, '<ohne Ort>'), (1, 'Warendorf'), (2, 'Stuttgart'), (3, 'Amberg'), (4, 'Ulm'), \
             (5, 'Heide'), (6, 'Marburg'), (7, 'Saarbrücken'), (8, 'Gernsbach'), (9, 'Frechen'), (10, 'Kiel');";

    pub(crate) fn tobis_source() -> TheaterSource {
        TheaterSource::Vs {
            theater: "tobis_Theater".into(),
            address: "tobis_Adresse".into(),
            city: "tobis_Ort".into(),
        }
    }

    pub(crate) fn sharc() -> ReferenceSource {
        ReferenceSource {
            name: "SHARC".into(),
            tables: vec![TheaterSource::Flat {
                table: "sharc_kino".into(),
                columns: FlatColumns {
                    id: "Kino ID".into(),
                    name: "Kino Name".into(),
                    ffa: "FFA ID".into(),
                    street: Some("Straße".into()),
                    postal_code: None,
                    city: Some("Stadt".into()),
                },
            }],
        }
    }

    fn database_with(sources: Vec<ReferenceSource>) -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(TABLES).unwrap();
        let mut store = ReferenceStore::default();
        for source in sources {
            store.set(source).unwrap();
        }
        reference::load(&connection, &store, None).unwrap();
        connection
    }

    pub(crate) fn database() -> Connection {
        database_with(vec![sharc()])
    }

    fn tobis() -> FillDefinition {
        FillDefinition {
            name: "TOBIS".into(),
            source: tobis_source(),
            decisions: BTreeMap::new(),
            assessments: BTreeMap::new(),
        }
    }

    fn lines(connection: &Connection) -> Vec<String> {
        rows(connection, "tobis", None, 100)
            .unwrap()
            .iter()
            .map(|row| {
                format!(
                    "{} {} {}{} | {}",
                    row.theater_id,
                    row.status.as_str(),
                    row.proposed_ffa.map_or("-".into(), |number| number.to_string()),
                    if row.number_in_use { " (in use)" } else { "" },
                    row.reason.as_deref().unwrap_or("-")
                )
            })
            .collect()
    }

    fn texts(connection: &Connection, sql: &str) -> Vec<String> {
        let mut statement = connection.prepare(sql).unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<duckdb::Result<_>>()
            .unwrap()
    }

    fn result(connection: &Connection) -> Vec<String> {
        texts(
            connection,
            "SELECT theater_id || ' ' || ffa_nr || ' ' || origin FROM matchduck_fill_result",
        )
    }

    fn decide_and_mirror(connection: &Connection, store: &mut FillStore, theater_id: &str, change: DecisionChange) -> Result<()> {
        let definition = decide(connection, store, "tobis", theater_id, change)?;
        mirror_decisions(connection, &definition)
    }

    #[test]
    fn every_status_and_every_failed_auto_rule_has_its_reason() {
        let connection = database();

        run(&connection, &tobis()).unwrap();

        assert_eq!(
            lines(&connection),
            [
                "101 auto 1004 | -",
                "102 auto 2001 | -",
                "103 review 2001 | SHARC has 2001 for EM, Bolzstr. 4, Stuttgart, another cinema at the same address. \
                 Check whether it's this theater.",
                "104 review 4001 | SHARC has 4001 for Ring, Spitalgraben 2, Amberg; only the name agrees, the address \
                 doesn't. Check whether the theater moved.",
                "105 review 3001 | Several cinemas match: SHARC has 3001 for Capitol, Marktstr. 1, Ulm; SHARC has 3002 \
                 for Capitol Ulm, Marktstraße 1, Ulm. Choose one.",
                "106 review 5001 | SHARC has 5001 for Lichtblick, Süderstr. 22, Heide, but the reference disputes the \
                 number. Check its issues in the reference.",
                "107 review 6001 (in use) | SHARC has 6001 for Capitol, Biegenstr. 8, Marburg, but theater 108 already \
                 has it.",
                "108 differs - | The customer has 6001, but the reference has it only for other cinemas: SHARC has it \
                 for Capitol, Biegenstr. 8, Marburg.",
                "109 review 7001 | SHARC has 7001 for Filmhaus, Mainzer Str. 8, Saarbrücken, but theater 110 would get \
                 it as well.",
                "110 review 7001 | SHARC has 7001 for Filmhaus, Mainzer Str. 8, Saarbrücken, but theater 109 would get \
                 it as well.",
                "111 none - | -",
                "112 hasNumber - | -",
                "113 differs - | SHARC has 1513 for Linden-Theater, Lindenstr. 16, Frechen, which looks like the same \
                 cinema; the customer has 15130.",
                "114 hasNumber - | -",
                "115 none - | -",
            ]
        );
    }

    #[test]
    fn candidates_are_ranked_per_number_and_cinemas_of_one_building_are_told_apart_by_name() {
        let connection = database();

        run(&connection, &tobis()).unwrap();

        let candidates = |theater_id: &str| -> Vec<String> {
            row(&connection, "TOBIS", theater_id)
                .unwrap()
                .candidates
                .iter()
                .map(|candidate| format!("{} {} {} {}:{}", candidate.ffa_nr, candidate.verdict, candidate.number_status, candidate.source, candidate.id))
                .collect()
        };
        assert_eq!(candidates("102"), ["2001 same single SHARC:2", "2002 sameAddress single SHARC:3"]);
        assert_eq!(candidates("103"), ["2001 sameAddress single SHARC:2", "2002 sameAddress single SHARC:3"]);
        assert_eq!(candidates("106"), ["5001 same disputed SHARC:7"]);
        assert_eq!(candidates("111"), Vec::<String>::new());
    }

    #[test]
    fn a_differing_theater_lists_the_reference_rows_that_have_its_own_number() {
        let connection = database();

        run(&connection, &tobis()).unwrap();

        let holders = |theater_id: &str| -> Vec<String> {
            row(&connection, "TOBIS", theater_id)
                .unwrap()
                .reference_holders
                .iter()
                .map(|side| format!("{} {}:{} {}", side.ffa, side.source, side.id, side.name))
                .collect()
        };
        assert_eq!(holders("108"), ["6001 SHARC:9 Capitol"]);
        // 15130 is in no reference source; a theater that doesn't differ gets no holders.
        assert_eq!(holders("113"), Vec::<String>::new());
        assert_eq!(holders("112"), Vec::<String>::new());
    }

    #[test]
    fn a_number_the_reference_has_for_the_same_name_in_another_town_is_no_difference() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(TABLES).unwrap();
        connection
            .execute_batch(
                "INSERT INTO sharc_kino VALUES (13, 'Central', 'Hauptstr. 9', 'Bonn', '9101'), (14, 'Lux', 'Hauptstr. 9', 'Bonn', '9102'); \
                 INSERT INTO tobis_Adresse VALUES (12, 'Ring 2', '24105', 10); \
                 INSERT INTO tobis_Theater VALUES (116, 'Central', 12, 9101), (117, 'Apollo', 12, 9102);",
            )
            .unwrap();
        let mut store = ReferenceStore::default();
        store.set(sharc()).unwrap();
        reference::load(&connection, &store, None).unwrap();

        run(&connection, &tobis()).unwrap();

        let statuses: Vec<String> = lines(&connection)
            .into_iter()
            .filter(|line| line.starts_with("116 ") || line.starts_with("117 "))
            .collect();
        assert_eq!(
            statuses,
            [
                "116 hasNumber - | -",
                "117 differs - | The customer has 9102, but the reference has it only for other cinemas: SHARC has it \
                 for Lux, Hauptstr. 9, Bonn.",
            ]
        );
    }

    #[test]
    fn number_holders_name_the_theaters_that_have_the_proposed_number() {
        let connection = database();
        connection
            .execute_batch("UPDATE tobis_Theater SET FFANr = 6001 WHERE TheaterID = 114")
            .unwrap();

        run(&connection, &tobis()).unwrap();

        let holders = |theater_id: &str| row(&connection, "TOBIS", theater_id).unwrap().number_holders;
        assert_eq!(holders("107"), ["108", "114"]);
        assert!(row(&connection, "TOBIS", "107").unwrap().number_in_use);
        assert_eq!(holders("101"), Vec::<String>::new());
        assert_eq!(holders("108"), Vec::<String>::new());
    }

    #[test]
    fn rows_of_the_customers_own_table_are_no_evidence() {
        let connection = database_with(vec![
            sharc(),
            ReferenceSource { name: "TOBIS".into(), tables: vec![tobis_source()] },
        ]);

        run(&connection, &tobis()).unwrap();

        assert_eq!(
            texts(&connection, "SELECT DISTINCT ref_source FROM matchduck_fill_candidates"),
            ["SHARC"]
        );
        let statuses: Vec<String> = lines(&connection)
            .into_iter()
            .filter(|line| line.starts_with("112 ") || line.starts_with("115 "))
            .collect();
        assert_eq!(statuses, ["112 hasNumber - | -", "115 none - | -"]);

        let only_own = database_with(vec![ReferenceSource { name: "TOBIS".into(), tables: vec![tobis_source()] }]);
        assert_eq!(
            run(&only_own, &tobis()).unwrap_err().to_string(),
            "The reference holds only the theaters of tobis_Theater, the customer's own table. Add another \
             reference source, such as SHARC, before you run the fill."
        );
    }

    #[test]
    fn decisions_change_the_result_and_never_touch_a_theater_with_a_number() {
        let connection = database();
        let mut store = FillStore::default();
        store.set("TOBIS", tobis_source()).unwrap();
        run(&connection, &store.customers[0]).unwrap();
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto"]);

        decide_and_mirror(&connection, &mut store, "103", DecisionChange::Accept { ffa_nr: 2002 }).unwrap();
        decide_and_mirror(&connection, &mut store, "101", DecisionChange::Reject).unwrap();
        decide_and_mirror(&connection, &mut store, "102", DecisionChange::Accept { ffa_nr: 2003 }).unwrap();
        assert_eq!(result(&connection), ["102 2003 manual", "103 2002 manual"]);

        decide_and_mirror(&connection, &mut store, "101", DecisionChange::Clear).unwrap();
        decide_and_mirror(&connection, &mut store, "102", DecisionChange::Clear).unwrap();
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto", "103 2002 manual"]);

        let errors: Vec<String> = [
            ("112", DecisionChange::Accept { ffa_nr: 1234 }),
            ("103", DecisionChange::Accept { ffa_nr: 0 }),
            ("999", DecisionChange::Reject),
        ]
        .into_iter()
        .map(|(theater_id, change)| decide(&connection, &mut store, "tobis", theater_id, change).unwrap_err().to_string())
        .collect();
        assert_eq!(
            errors,
            [
                "Theater 112 already has FFA number 8001; matchduck never overwrites a number.",
                "0 isn't an FFA number. Give a number of up to 7 digits for theater 103.",
                "Theater 999 isn't in the last fill run for TOBIS. Run the fill again, or choose another theater.",
            ]
        );

        connection
            .execute_batch("INSERT INTO matchduck_fill_decisions VALUES ('TOBIS', '112', 'accept', 1234, 'person', NULL, true, NULL)")
            .unwrap();
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto", "103 2002 manual"]);

        let summary = customer_summary(&connection, &store.customers[0]).unwrap();
        let counts = &summary.counts;
        assert_eq!(
            (counts.accepted, counts.rejected, counts.obsolete, counts.to_fill),
            (1, 0, 1, 3)
        );
        let decided = row(&connection, "TOBIS", "103").unwrap();
        assert_eq!(decided.decision.map(untimed), Some(Decided::by_person(Decision::Accept { ffa_nr: 2002 })));
    }

    #[test]
    fn a_decision_for_a_theater_that_got_a_number_is_obsolete() {
        let connection = database();
        let mut store = FillStore::default();
        store.set("TOBIS", tobis_source()).unwrap();
        run(&connection, &store.customers[0]).unwrap();
        decide_and_mirror(&connection, &mut store, "103", DecisionChange::Accept { ffa_nr: 2002 }).unwrap();
        decide_and_mirror(&connection, &mut store, "104", DecisionChange::Reject).unwrap();

        connection
            .execute_batch("UPDATE tobis_Theater SET FFANr = 2002 WHERE TheaterID = 103")
            .unwrap();
        let summary = run(&connection, &store.customers[0]).unwrap();

        let counts = &summary.counts;
        assert_eq!(
            (counts.accepted, counts.rejected, counts.obsolete, counts.to_fill),
            (0, 1, 1, 2)
        );
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto"]);
        assert_eq!(store.customers[0].decisions.len(), 2);
    }

    #[test]
    fn the_self_check_counts_correct_wrong_and_undecided_and_the_counts_add_up() {
        let connection = database();

        let summary = run(&connection, &tobis()).unwrap();

        assert_eq!(
            summary.check,
            SelfCheck { known: 4, correct: 1, wrong: 1, undecided: 2 }
        );
        let counts = &summary.counts;
        assert_eq!(
            [counts.theaters, counts.has_number, counts.differs, counts.auto, counts.review, counts.none, counts.to_fill],
            [15, 2, 2, 2, 7, 2, 2]
        );
        assert!(summary.ran_at.is_some() && summary.problem.is_none());
    }

    #[test]
    fn the_self_check_calls_a_disagreement_with_the_customers_own_reference_rows_wrong() {
        let without_own = run(&database(), &tobis()).unwrap().check;
        let connection = database_with(vec![
            sharc(),
            ReferenceSource { name: "TOBIS".into(), tables: vec![tobis_source()] },
        ]);
        // SHARC's 1513 and the customer's 15130 for the Linden-Theater dispute each other.
        assert_eq!(
            texts(&connection, "SELECT status FROM matchduck_reference_numbers WHERE ffa_nr = 1513"),
            ["disputed"]
        );

        let check = run(&connection, &tobis()).unwrap().check;

        assert_eq!(check, without_own);
        assert_eq!(check.wrong, 1);
    }

    #[test]
    fn a_number_that_doesnt_fit_the_theater_goes_to_the_review() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(TABLES).unwrap();
        connection
            .execute_batch(
                "INSERT INTO sharc_kino VALUES \
                     (20, 'Open Air Kino Seebühne', 'Am See 1', 'Kiel', '1000123'), \
                     (21, 'Metro', 'Holtenauer Str. 100', 'Kiel', '1000456'), \
                     (22, 'Studio', 'Wilhelminenstr. 10', 'Kiel', '440101'); \
                 INSERT INTO tobis_Theater VALUES (120, 'Open Air Kino Seebühne', 12, 0), (121, 'Metro', 13, 0), \
                     (122, 'Studio', 14, 0), (123, 'Metro', 13, 1000456); \
                 INSERT INTO tobis_Adresse VALUES (12, 'Am See 1', '24105', 10), (13, 'Holtenauer Str. 100', '24105', 10), \
                     (14, 'Wilhelminenstr. 10', '24105', 10);",
            )
            .unwrap();
        let mut store = ReferenceStore::default();
        store.set(sharc()).unwrap();
        reference::load(&connection, &store, None).unwrap();
        let before = run(&database(), &tobis()).unwrap().check;

        let summary = run(&connection, &tobis()).unwrap();

        let found: Vec<String> = lines(&connection)
            .into_iter()
            .filter(|line| line.starts_with("12"))
            .collect();
        assert_eq!(
            found,
            [
                "120 auto 1000123 | -",
                "121 review 1000456 (in use) | SHARC has 1000456 for Metro, Holtenauer Str. 100, Kiel, but theater 123 \
                 already has it.",
                "122 review 440101 | SHARC has 440101 for Studio, Wilhelminenstr. 10, Kiel, but an FFA number has 4 \
                 digits, or 7 for an open-air venue. Check the number before you accept it.",
                "123 hasNumber - | -",
            ]
        );
        // The self-check follows the same rule: it leaves 123 to the review.
        assert_eq!(
            summary.check,
            SelfCheck { known: before.known + 1, undecided: before.undecided + 1, ..before }
        );

        connection.execute_batch("DELETE FROM tobis_Theater WHERE TheaterID = 123").unwrap();
        run(&connection, &tobis()).unwrap();
        let metro: Vec<String> = lines(&connection)
            .into_iter()
            .filter(|line| line.starts_with("121 "))
            .collect();
        assert_eq!(
            metro,
            ["121 review 1000456 | SHARC has 1000456 for Metro, Holtenauer Str. 100, Kiel, the 7-digit number of an \
              open-air or drive-in venue, and the theater's name doesn't say it is one. Check whether it's the \
              open-air venue or the regular cinema."]
        );
    }

    #[test]
    fn a_name_says_open_air_by_its_words() {
        for name in [
            "Open Air Kino Friedberg",
            "Fiege Kino Open-Air",
            "OpenAir in Krämers Hof",
            "Sommer OA Burg Lindenfels",
            "Freiluftkino am Spreebogen",
            "Erlebnis Autokino Minden",
            "Fürstenfelder Kinosommer",
            "Zittauer Filmnächte",
            "SubaLi Wanderkino",
            "Mondscheinkino Tönning",
        ] {
            assert!(name_says_open_air(name), "{name}");
        }
        for name in ["Filmrauschpalast", "Kino Zukunft", "Roxy", "Kino Büsum", "Broadway"] {
            assert!(!name_says_open_air(name), "{name}");
        }
    }

    #[test]
    fn a_run_is_outdated_once_the_reference_it_read_changed() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(TABLES).unwrap();
        let mut store = ReferenceStore::default();
        store.set(sharc()).unwrap();
        reference::load(&connection, &store, None).unwrap();
        let outdated = || customer_summary(&connection, &tobis()).unwrap().outdated;

        assert_eq!(run(&connection, &tobis()).unwrap().outdated, None);
        // Loading the same rows again changes nothing that the fill reads.
        reference::load(&connection, &store, None).unwrap();
        assert_eq!(outdated(), None);

        connection
            .execute_batch("INSERT INTO sharc_kino VALUES (30, 'Schauburg', 'Holtenauer Str. 162', 'Kiel', '9002')")
            .unwrap();
        reference::load(&connection, &store, None).unwrap();
        assert_eq!(
            outdated().as_deref(),
            Some(
                "The reference changed after this run, so the counts, the review, and the export are from the old \
                 reference. Run the fill again."
            )
        );
        assert_eq!(run(&connection, &tobis()).unwrap().outdated, None);

        // A run of an older version has no stamp: a source loaded after it counts as a change.
        connection.execute_batch("UPDATE matchduck_fill_runs SET reference_stamp = NULL").unwrap();
        assert_eq!(outdated(), None);
        reference::load(&connection, &store, None).unwrap();
        assert!(outdated().is_some());
    }

    #[test]
    fn an_empty_reference_is_refused_and_the_overview_creates_nothing() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(TABLES).unwrap();
        let mut store = FillStore::default();
        store.set("TOBIS", tobis_source()).unwrap();

        let listed = overview(&connection, &store).unwrap();

        assert_eq!(listed.len(), 1);
        assert!(listed[0].ran_at.is_none());
        assert!(!tables_exist(&connection).unwrap());
        assert_eq!(
            run(&connection, &tobis()).unwrap_err().to_string(),
            "The reference is empty. Add a reference source, such as SHARC, before you run the fill."
        );
        assert_eq!(
            store.set(" ", tobis_source()).unwrap_err().to_string(),
            "Give the customer a name, such as TOBIS."
        );
    }

    #[test]
    fn a_missing_table_is_named_and_the_counts_stay_from_the_last_run() {
        let connection = database();
        run(&connection, &tobis()).unwrap();
        connection.execute_batch("DROP TABLE tobis_Ort").unwrap();

        let listed = overview(&connection, &FillStore { customers: vec![tobis()] }).unwrap();

        assert_eq!(
            listed[0].problem.as_deref(),
            Some("The table tobis_Ort doesn't exist. Import it again and run the fill; the counts are from the last run.")
        );
        assert_eq!(listed[0].counts.theaters, 15);
    }

    #[test]
    fn an_invalid_number_is_flagged_and_left_alone() {
        let connection = database();
        connection
            .execute_batch(
                "CREATE TABLE kunde (id VARCHAR, name VARCHAR, ffa VARCHAR); \
                 INSERT INTO kunde VALUES ('1', 'Scala', '12a'), ('2', 'Scala', '-');",
            )
            .unwrap();
        let mut store = FillStore::default();
        let source = TheaterSource::Flat {
            table: "kunde".into(),
            columns: FlatColumns {
                id: "id".into(),
                name: "name".into(),
                ffa: "ffa".into(),
                street: None,
                postal_code: None,
                city: None,
            },
        };
        store.set("Kunde", source).unwrap();
        run(&connection, &store.customers[0]).unwrap();

        let rows = rows(&connection, "kunde", Some(FillStatus::Differs), 10).unwrap();

        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].reason.as_deref(),
            Some("The customer has \"12a\" as the FFA number, which isn't a number; correct it in the customer's data.")
        );
        assert!(decide(&connection, &mut store, "kunde", "1", DecisionChange::Accept { ffa_nr: 1004 }).is_err());
    }

    fn ran(connection: &Connection) -> FillStore {
        let mut store = FillStore::default();
        store.set("TOBIS", tobis_source()).unwrap();
        run(connection, &store.customers[0]).unwrap();
        store
    }

    /// The decision without its time, which every new decision gets.
    fn untimed(decided: Decided) -> Decided {
        assert!(decided.at.is_some(), "{decided:?}");
        Decided { at: None, ..decided }
    }

    fn assistant_decides(
        connection: &Connection,
        store: &mut FillStore,
        theater_id: &str,
        change: DecisionChange,
        note: &str,
    ) -> Result<()> {
        let definition = assistant_decide(connection, store, "tobis", theater_id, change, note)?;
        mirror_decisions(connection, &definition)
    }

    #[test]
    fn a_fill_json_without_the_new_fields_holds_a_persons_decisions() {
        let store: FillStore = serde_json::from_str(
            r#"{ "customers": [ { "name": "TOBIS",
                 "source": { "kind": "vs", "theater": "tobis_Theater", "address": "tobis_Adresse", "city": "tobis_Ort" },
                 "decisions": { "103": { "kind": "accept", "ffaNr": 2002 }, "104": { "kind": "reject" } } } ] }"#,
        )
        .unwrap();

        let customer = &store.customers[0];
        assert_eq!(customer.decisions["103"], Decided::by_person(Decision::Accept { ffa_nr: 2002 }));
        assert_eq!(customer.decisions["104"], Decided::by_person(Decision::Reject));
        assert!(customer.assessments.is_empty());
        assert_eq!(
            serde_json::to_value(&customer.decisions["103"]).unwrap(),
            serde_json::json!({ "kind": "accept", "ffaNr": 2002, "by": "person", "note": null, "confirmed": true, "at": null })
        );
        let assessment: Assessment = serde_json::from_str(r#"{ "verdict": "referenceRight" }"#).unwrap();
        assert_eq!(
            assessment,
            Assessment { verdict: AssessmentVerdict::ReferenceRight, note: None, by: DecidedBy::Person, confirmed: true, at: None }
        );
    }

    #[test]
    fn an_assistant_accept_counts_at_once_and_is_manual_once_a_person_confirms_it() {
        let connection = database();
        let mut store = ran(&connection);

        assistant_decides(&connection, &mut store, "103", DecisionChange::Accept { ffa_nr: 2002 }, " Same building,\nthe operator's name. ")
            .unwrap();

        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto", "103 2002 assistant"]);
        let decided = row(&connection, "TOBIS", "103").unwrap().decision.unwrap();
        assert_eq!(
            untimed(decided),
            Decided {
                decision: Decision::Accept { ffa_nr: 2002 },
                by: DecidedBy::Assistant,
                note: Some("Same building, the operator's name.".into()),
                confirmed: false,
                at: None,
            }
        );
        let counts = customer_summary(&connection, &store.customers[0]).unwrap().counts;
        assert_eq!(
            (counts.accepted, counts.assistant_decisions, counts.to_fill, counts.to_fill_assistant),
            (1, 1, 3, 1)
        );

        let ids = vec!["103".to_owned()];
        let definition = confirm(&mut store, "TOBIS", Some(ids.as_slice())).unwrap();
        mirror_decisions(&connection, &definition).unwrap();

        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto", "103 2002 manual"]);
        let decided = row(&connection, "TOBIS", "103").unwrap().decision.unwrap();
        assert_eq!((decided.by, decided.confirmed), (DecidedBy::Assistant, true));
        assert_eq!(decided.note.as_deref(), Some("Same building, the operator's name."));
        let counts = customer_summary(&connection, &store.customers[0]).unwrap().counts;
        assert_eq!((counts.assistant_decisions, counts.to_fill_assistant), (0, 0));
        assert_eq!(
            assistant_decides(&connection, &mut store, "103", DecisionChange::Clear, "").unwrap_err().to_string(),
            "A person decided theater 103 already; the assistant can't change or clear that decision. Leave the \
             theater as it is."
        );
    }

    #[test]
    fn the_assistant_is_refused_what_stays_for_a_person() {
        let connection = database();
        let mut store = ran(&connection);
        decide_and_mirror(&connection, &mut store, "104", DecisionChange::Reject).unwrap();
        let note = "One sentence.";
        let long = "x".repeat(501);

        let errors: Vec<String> = [
            ("104", DecisionChange::Accept { ffa_nr: 4001 }, note),
            ("103", DecisionChange::Accept { ffa_nr: 9999 }, note),
            ("107", DecisionChange::Accept { ffa_nr: 6001 }, note),
            ("103", DecisionChange::Accept { ffa_nr: 2001 }, note),
            ("106", DecisionChange::Accept { ffa_nr: 5001 }, note),
            ("103", DecisionChange::Accept { ffa_nr: 2002 }, " \n "),
            ("103", DecisionChange::Reject, long.as_str()),
            ("101", DecisionChange::Reject, note),
            ("108", DecisionChange::Reject, note),
            ("999", DecisionChange::Reject, note),
        ]
        .into_iter()
        .map(|(theater_id, change, note)| {
            assistant_decide(&connection, &mut store, "tobis", theater_id, change, note).unwrap_err().to_string()
        })
        .collect();

        assert_eq!(
            errors,
            [
                "A person decided theater 104 already; the assistant can't change or clear that decision. Leave the \
                 theater as it is.",
                "9999 isn't a candidate of theater 103; the assistant may accept only a candidate's number (2001, 2002). \
                 Choose noNumber if no candidate is this cinema, or leave the theater for a person.",
                "Theater 108 has 6001 already, so a person decides theater 107: one number on two theaters needs a \
                 person's judgement. Leave it open, suggest 6001 for a person to accept, or choose noNumber if the \
                 candidate is clearly another venue.",
                "Theater 102 gets 2001 in the export already, so a person decides theater 103: one number on two \
                 theaters needs a person's judgement. Leave it open, suggest 2001 for a person to accept, or choose \
                 noNumber if the candidate is clearly another venue.",
                "The reference disputes 5001, so a person decides theater 106. Leave it open, suggest 5001 for a \
                 person to accept, or choose noNumber if the candidate is clearly another venue.",
                "Give a note for theater 103: one sentence on what convinced you. A person reads it when checking the \
                 assistant's decisions.",
                "The note for theater 103 has 501 characters; keep it to 500, one sentence on what convinced you.",
                "Theater 101 has the status auto in the last run; the assistant decides only theaters with the status \
                 review. Use fill_assess for a theater that differs.",
                "Theater 108 has the status differs in the last run; the assistant decides only theaters with the \
                 status review. Use fill_assess for a theater that differs.",
                "Theater 999 isn't in the last fill run for TOBIS. Run the fill again.",
            ]
        );
        assert_eq!(
            assistant_assess(&connection, &mut store, "tobis", "103", Some(AssessmentVerdict::Unclear), note)
                .unwrap_err()
                .to_string(),
            "Theater 103 has the status review in the last run; only a theater with the status differs gets an \
             assessment. Use fill_decide for a theater in the review."
        );
        assert_eq!(
            assistant_assess(&connection, &mut store, "tobis", "108", Some(AssessmentVerdict::Unclear), "")
                .unwrap_err()
                .to_string(),
            "Give a note for theater 108: one sentence on what convinced you. A person reads it when checking the \
             assistant's decisions."
        );
        assert_eq!(store.customers[0].decisions.len(), 1);
        assert!(store.customers[0].assessments.is_empty());

        assistant_decides(&connection, &mut store, "105", DecisionChange::Reject, "Both candidates are other venues.").unwrap();
        assert_eq!(customer_summary(&connection, &store.customers[0]).unwrap().counts.assistant_decisions, 1);
        assistant_decides(&connection, &mut store, "105", DecisionChange::Clear, "").unwrap();
        assert!(!store.customers[0].decisions.contains_key("105"));
    }

    #[test]
    fn an_assistant_suggestion_waits_for_a_person_and_never_reaches_the_export() {
        let connection = database();
        let mut store = ran(&connection);
        let note = "Same EDINr as the SHARC cinema.";

        assistant_decides(&connection, &mut store, "106", DecisionChange::Suggest { ffa_nr: 5001 }, note).unwrap();
        assistant_decides(&connection, &mut store, "103", DecisionChange::Suggest { ffa_nr: 2001 }, note).unwrap();

        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto"]);
        assert_eq!(
            untimed(row(&connection, "TOBIS", "106").unwrap().decision.unwrap()),
            Decided {
                decision: Decision::Suggest { ffa_nr: 5001 },
                by: DecidedBy::Assistant,
                note: Some(note.into()),
                confirmed: false,
                at: None,
            }
        );
        let counts = customer_summary(&connection, &store.customers[0]).unwrap().counts;
        assert_eq!((counts.assistant_decisions, counts.assistant_suggestions, counts.to_fill), (0, 2, 2));
        let undecided = page(&connection, "TOBIS", FillStatus::Review, true, 0, 50).unwrap();
        assert!(undecided.rows.iter().all(|row| row.theater_id != "106" && row.theater_id != "103"));

        let definition = confirm(&mut store, "TOBIS", None).unwrap();
        mirror_decisions(&connection, &definition).unwrap();
        assert!(!row(&connection, "TOBIS", "106").unwrap().decision.unwrap().confirmed);

        decide_and_mirror(&connection, &mut store, "106", DecisionChange::Accept { ffa_nr: 5001 }).unwrap();
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto", "106 5001 manual"]);
        assistant_decides(&connection, &mut store, "103", DecisionChange::Clear, "").unwrap();
        assert!(!store.customers[0].decisions.contains_key("103"));
    }

    #[test]
    fn a_suggestion_is_only_for_a_number_the_assistant_may_not_accept() {
        let connection = database();
        let mut store = ran(&connection);
        let note = "One sentence.";

        let errors: Vec<String> = [
            ("103", DecisionChange::Suggest { ffa_nr: 2002 }),
            ("103", DecisionChange::Suggest { ffa_nr: 9999 }),
        ]
        .into_iter()
        .map(|(theater_id, change)| {
            assistant_decide(&connection, &mut store, "tobis", theater_id, change, note).unwrap_err().to_string()
        })
        .collect();

        assert_eq!(
            errors,
            [
                "Nothing keeps the assistant from accepting 2002 for theater 103; a suggestion is only for a number \
                 the reference disputes or another theater has or gets. Accept it if you are confident.",
                "9999 isn't a candidate of theater 103; the assistant may accept only a candidate's number (2001, 2002). \
                 Choose noNumber if no candidate is this cinema, or leave the theater for a person.",
            ]
        );
        assert_eq!(
            decide(&connection, &mut store, "tobis", "106", DecisionChange::Suggest { ffa_nr: 5001 })
                .unwrap_err()
                .to_string(),
            "Only the assistant suggests a number. Accept the number for theater 106, or leave it without one."
        );
        assert!(store.customers[0].decisions.is_empty());
    }

    #[test]
    fn a_person_replaces_an_assistant_decision() {
        let connection = database();
        let mut store = ran(&connection);
        assistant_decides(&connection, &mut store, "103", DecisionChange::Reject, "Another cinema in the building.").unwrap();

        decide_and_mirror(&connection, &mut store, "103", DecisionChange::Accept { ffa_nr: 2002 }).unwrap();

        assert_eq!(
            row(&connection, "TOBIS", "103").unwrap().decision.map(untimed),
            Some(Decided::by_person(Decision::Accept { ffa_nr: 2002 }))
        );
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto", "103 2002 manual"]);
        assert_eq!(customer_summary(&connection, &store.customers[0]).unwrap().counts.assistant_decisions, 0);
    }

    #[test]
    fn assessments_survive_a_run_and_become_obsolete_when_the_theater_no_longer_differs() {
        let connection = database();
        let mut store = ran(&connection);
        let definition = assistant_assess(
            &connection,
            &mut store,
            "tobis",
            "108",
            Some(AssessmentVerdict::ReferenceRight),
            "The reference has the number for another cinema in town.",
        )
        .unwrap();
        mirror_decisions(&connection, &definition).unwrap();
        let change = AssessmentChange { verdict: AssessmentVerdict::TheaterRight, note: None };
        let definition = assess(&connection, &mut store, "tobis", "113", Some(change)).unwrap();
        mirror_decisions(&connection, &definition).unwrap();

        assert_eq!(
            row(&connection, "TOBIS", "108").unwrap().assessment.map(|assessment| {
                assert!(assessment.at.is_some(), "{assessment:?}");
                Assessment { at: None, ..assessment }
            }),
            Some(Assessment {
                verdict: AssessmentVerdict::ReferenceRight,
                note: Some("The reference has the number for another cinema in town.".into()),
                by: DecidedBy::Assistant,
                confirmed: false,
                at: None,
            })
        );
        let counts = customer_summary(&connection, &store.customers[0]).unwrap().counts;
        assert_eq!((counts.assessed, counts.assistant_assessments, counts.obsolete), (2, 1, 0));
        assert_eq!(
            assistant_assess(&connection, &mut store, "tobis", "113", None, "").unwrap_err().to_string(),
            "A person assessed theater 113 already; the assistant can't change or clear that assessment. Leave the \
             theater as it is."
        );
        assert_eq!(
            assess(&connection, &mut store, "tobis", "103", None).unwrap_err().to_string(),
            "Theater 103 doesn't differ from the reference in the last run, so there is nothing to assess. Run the \
             fill again if the data changed."
        );
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto"]);

        connection
            .execute_batch("UPDATE tobis_Theater SET FFANr = 1513 WHERE TheaterID = 113")
            .unwrap();
        let summary = run(&connection, &store.customers[0]).unwrap();

        let counts = &summary.counts;
        assert_eq!((counts.assessed, counts.assistant_assessments, counts.obsolete), (1, 1, 1));
        assert_eq!(store.customers[0].assessments.len(), 2);
        assert_eq!(row(&connection, "TOBIS", "113").unwrap().status, FillStatus::HasNumber);

        let definition = confirm(&mut store, "TOBIS", None).unwrap();
        mirror_decisions(&connection, &definition).unwrap();
        let assessment = row(&connection, "TOBIS", "108").unwrap().assessment.unwrap();
        assert_eq!((assessment.by, assessment.confirmed), (DecidedBy::Assistant, true));
        assert_eq!(customer_summary(&connection, &store.customers[0]).unwrap().counts.assistant_assessments, 0);
    }

    #[test]
    fn decision_tables_of_the_first_version_get_the_new_columns_and_keep_their_rows() {
        let connection = database();
        run(&connection, &tobis()).unwrap();
        connection
            .execute_batch(
                "DROP VIEW matchduck_fill_conflicts; DROP VIEW matchduck_fill_result; DROP TABLE matchduck_fill_decisions; \
                 DROP TABLE matchduck_fill_assessments; ALTER TABLE matchduck_fill_runs DROP COLUMN reference_stamp; \
                 ALTER TABLE matchduck_fill_runs DROP COLUMN run_stamp; \
                 CREATE TABLE matchduck_fill_decisions (customer VARCHAR NOT NULL, theater_id VARCHAR NOT NULL, \
                     kind VARCHAR NOT NULL, ffa_nr INTEGER); \
                 INSERT INTO matchduck_fill_decisions VALUES ('TOBIS', '101', 'reject', NULL); \
                 CREATE VIEW matchduck_fill_result AS \
                     SELECT customer, theater_id, ffa_nr, 'manual' AS origin FROM matchduck_fill_decisions;",
            )
            .unwrap();
        assert!(needs_upgrade(&connection).unwrap());
        assert!(rows(&connection, "tobis", None, 100).unwrap().is_empty());

        upgrade(&connection).unwrap();

        assert!(!needs_upgrade(&connection).unwrap() && tables_exist(&connection).unwrap());
        let summary = customer_summary(&connection, &tobis()).unwrap();
        assert!(summary.ran_at.is_some() && summary.outdated.is_none() && summary.run_stamp.is_none());
        assert_eq!(
            texts(
                &connection,
                "SELECT theater_id || ' ' || kind || ' ' || decided_by || ' ' || CAST(confirmed AS VARCHAR) \
                 FROM matchduck_fill_decisions"
            ),
            ["101 reject person true"]
        );
        assert_eq!(result(&connection), ["102 2001 auto"]);
        let decided = row(&connection, "TOBIS", "101").unwrap().decision;
        assert_eq!(decided, Some(Decided::by_person(Decision::Reject)));
        let mut store = FillStore { customers: vec![tobis()] };
        decide_and_mirror(&connection, &mut store, "103", DecisionChange::Accept { ffa_nr: 2002 }).unwrap();
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto", "103 2002 manual"]);
    }

    fn conflicts(connection: &Connection) -> Vec<String> {
        texts(
            connection,
            "SELECT concat_ws(' | ', customer, theater_id, coalesce(CAST(their_ffa AS VARCHAR), '-'), \
                    coalesce(CAST(reference_ffa AS VARCHAR), '-'), coalesce(reference_source, '-'), \
                    coalesce(reference_id, '-'), coalesce(reference_name, '-'), coalesce(\"match\", '-'), \
                    coalesce(number_status, '-'), coalesce(assessment, '-'), coalesce(assessment_note, '-'), \
                    coalesce(assessed_by, '-'), coalesce(CAST(assessment_confirmed AS VARCHAR), '-')) \
             FROM matchduck_fill_conflicts",
        )
    }

    #[test]
    fn the_conflicts_view_lists_each_difference_with_the_cinema_the_reference_names() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(TABLES).unwrap();
        // A cinema of the same name elsewhere in town: the best candidate of 108, but not the holder of its number.
        connection
            .execute_batch("INSERT INTO sharc_kino VALUES (13, 'Cineplex', 'Am Markt 1', 'Marburg', '6100')")
            .unwrap();
        let mut references = ReferenceStore::default();
        references.set(sharc()).unwrap();
        reference::load(&connection, &references, None).unwrap();
        let mut store = ran(&connection);
        assert_eq!(row(&connection, "TOBIS", "108").unwrap().candidates[0].ffa_nr, 6100);

        assert_eq!(
            conflicts(&connection),
            [
                "TOBIS | 108 | 6001 | - | - | - | - | - | - | - | - | - | -",
                "TOBIS | 113 | 15130 | 1513 | SHARC | 12 | Linden-Theater | same | single | - | - | - | -",
            ]
        );

        let change = AssessmentChange { verdict: AssessmentVerdict::TheaterRight, note: Some("Checked by phone.".into()) };
        let definition = assess(&connection, &mut store, "tobis", "113", Some(change)).unwrap();
        mirror_decisions(&connection, &definition).unwrap();

        assert_eq!(
            conflicts(&connection)[1],
            "TOBIS | 113 | 15130 | 1513 | SHARC | 12 | Linden-Theater | same | single | theaterRight | Checked by phone. | \
             person | true"
        );
        assert_eq!(
            texts(&connection, "SELECT reason FROM matchduck_fill_conflicts WHERE theater_id = '108'"),
            ["The customer has 6001, but the reference has it only for other cinemas: SHARC has it for Capitol, \
              Biegenstr. 8, Marburg."]
        );
        let columns = texts(
            &connection,
            "SELECT column_name FROM duckdb_columns() WHERE table_name = 'matchduck_fill_conflicts' ORDER BY column_index",
        );
        assert_eq!(columns, CONFLICT_COLUMNS);
    }

    #[test]
    fn existing_fill_tables_without_the_conflicts_view_get_it_on_upgrade() {
        let connection = database();
        run(&connection, &tobis()).unwrap();
        connection.execute_batch("DROP VIEW matchduck_fill_conflicts").unwrap();
        assert!(needs_upgrade(&connection).unwrap());

        upgrade(&connection).unwrap();

        assert!(!needs_upgrade(&connection).unwrap());
        assert_eq!(
            texts(&connection, "SELECT theater_id FROM matchduck_fill_conflicts"),
            ["108", "113"]
        );
    }

    #[test]
    fn no_path_puts_a_number_on_a_theater_that_has_one() {
        let connection = database();
        let mut store = ran(&connection);
        let note = "One sentence.";
        let reference_right = || AssessmentChange { verdict: AssessmentVerdict::ReferenceRight, note: None };

        let refusals: Vec<String> = [
            decide(&connection, &mut store, "tobis", "112", DecisionChange::Accept { ffa_nr: 8001 }).err(),
            decide(&connection, &mut store, "tobis", "113", DecisionChange::Accept { ffa_nr: 1513 }).err(),
            assistant_decide(&connection, &mut store, "tobis", "112", DecisionChange::Accept { ffa_nr: 8001 }, note).err(),
            assistant_decide(&connection, &mut store, "tobis", "113", DecisionChange::Accept { ffa_nr: 1513 }, note).err(),
            assistant_assess(&connection, &mut store, "tobis", "112", Some(AssessmentVerdict::ReferenceRight), note).err(),
            assess(&connection, &mut store, "tobis", "112", Some(reference_right())).err(),
        ]
        .into_iter()
        .map(|error| error.map(|error| error.to_string()).unwrap_or_default())
        .collect();

        assert_eq!(
            refusals,
            [
                "Theater 112 already has FFA number 8001; matchduck never overwrites a number.",
                "Theater 113 already has FFA number 15130; matchduck never overwrites a number.",
                "Theater 112 has the status hasNumber in the last run; the assistant decides only theaters with the \
                 status review. Use fill_assess for a theater that differs.",
                "Theater 113 has the status differs in the last run; the assistant decides only theaters with the \
                 status review. Use fill_assess for a theater that differs.",
                "Theater 112 has the status hasNumber in the last run; only a theater with the status differs gets an \
                 assessment. Use fill_decide for a theater in the review.",
                "Theater 112 doesn't differ from the reference in the last run, so there is nothing to assess. Run the \
                 fill again if the data changed.",
            ]
        );
        assert!(store.customers[0].decisions.is_empty() && store.customers[0].assessments.is_empty());

        // An assessment that the reference is right changes no number.
        let definition = assess(&connection, &mut store, "tobis", "113", Some(reference_right())).unwrap();
        mirror_decisions(&connection, &definition).unwrap();
        let definition =
            assistant_assess(&connection, &mut store, "tobis", "108", Some(AssessmentVerdict::ReferenceRight), note).unwrap();
        mirror_decisions(&connection, &definition).unwrap();
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto"]);

        // Decisions left in fill.json for theaters that have a number, confirmed or not, have no effect.
        let decisions = &mut store.customers[0].decisions;
        decisions.insert("112".into(), Decided::by_person(Decision::Accept { ffa_nr: 9999 }));
        let assistant = |ffa_nr: u32, confirmed: bool| Decided {
            decision: Decision::Accept { ffa_nr },
            by: DecidedBy::Assistant,
            note: Some(note.to_owned()),
            confirmed,
            at: None,
        };
        decisions.insert("113".into(), assistant(1513, false));
        decisions.insert("114".into(), assistant(9002, true));
        run(&connection, &store.customers[0]).unwrap();
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto"]);
        assert_eq!(customer_summary(&connection, &store.customers[0]).unwrap().counts.obsolete, 3);
        let definition = confirm(&mut store, "TOBIS", None).unwrap();
        mirror_decisions(&connection, &definition).unwrap();
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto"]);

        // A theater that the assistant gave a number and that got one in the dump since keeps its own.
        store.customers[0].decisions.clear();
        assistant_decides(&connection, &mut store, "104", DecisionChange::Accept { ffa_nr: 4001 }, note).unwrap();
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto", "104 4001 assistant"]);
        connection
            .execute_batch("UPDATE tobis_Theater SET FFANr = 4002 WHERE TheaterID = 104")
            .unwrap();
        run(&connection, &store.customers[0]).unwrap();
        assert_eq!(result(&connection), ["101 1004 auto", "102 2001 auto"]);
        assert_eq!(row(&connection, "TOBIS", "104").unwrap().current_ffa, Some(4002));
    }

    const GENERATED_NAMES: [&str; 13] = [
        "Apfelkino", "Bergblick", "Comet", "Delta", "Elster", "Fuchsbau", "Glimmer", "Horizont", "Iris", "Jupiter",
        "Kranich", "Lotus", "Mondschein",
    ];
    const GENERATED_TOWNS: [&str; 10] = [
        "Amselfeld", "Buchenhain", "Dachsberg", "Erlenbrueck", "Finkenau", "Geissental", "Hasenbuehl", "Igelsheim",
        "Kauzenried", "Lerchenau",
    ];

    fn generated_flat(table: &str, id: &str, name: &str, ffa: &str, street: &str, city: &str) -> TheaterSource {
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

    fn generated_customer() -> TheaterSource {
        generated_flat("gen_kunde", "TheaterID", "Theater", "FFANr", "Strasse", "Ort")
    }

    /// Made up and deterministic, by `i % 7`: 0 no number (as 0, empty, `-`, or NULL) and the same cinema in source
    /// A, every 11th disputed by source B; 1 has the reference's number, every 3rd confirmed by B; 2 has another
    /// number; 3 another cinema at its address; 4 its name at another address; 5 no name in the reference; 6 a copy
    /// of theater `i - 6`, so two theaters would get one number. Names and towns repeat, so some theaters get
    /// candidates of others.
    fn generated(count: usize) -> Connection {
        let (mut theaters, mut a, mut b) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..count {
            let kind = i % 7;
            let base = if kind == 6 { i - 6 } else { i };
            // Kind 5 has a name no reference row has, so nothing matches it.
            let name = if kind == 5 { "Solitaer" } else { GENERATED_NAMES[base % 13] };
            let town = GENERATED_TOWNS[(base / 13) % 10];
            let street = format!("Hauptstraße {base}");
            let number = 3000 + base;
            let ffa = match kind {
                0 => ["'0'", "''", "'-'", "NULL"][(i / 7) % 4].to_owned(),
                1 => format!("'{number}'"),
                2 => format!("'{}'", 8000 + i),
                _ => "'0'".to_owned(),
            };
            theaters.push(format!("({}, '{name}', '{street}', '{town}', {ffa})", 10_000 + i));
            match kind {
                0..=2 => a.push(format!("({i}, '{name}', '{street}', '{town}', '{number}')")),
                3 => a.push(format!("({i}, 'Zentrum', '{street}', '{town}', '{number}')")),
                4 => a.push(format!("({i}, '{name}', 'Nebenweg {i}', '{town}', '{number}')")),
                _ => {}
            }
            if kind == 0 && i % 11 == 0 {
                b.push(format!("({i}, 'Waldbuehne', 'Waldweg 1', 'Fernau', '{number}')"));
            } else if kind == 1 && i % 3 == 0 {
                b.push(format!("({i}, '{name}', '{street}', '{town}', '{number}')"));
            }
        }
        assert!(!a.is_empty() && !b.is_empty());
        let connection = Connection::open_in_memory().unwrap();
        let columns = "(\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, \"Straße\" VARCHAR, Stadt VARCHAR, \"FFA ID\" VARCHAR)";
        connection
            .execute_batch(&format!(
                "CREATE TABLE gen_kunde (TheaterID INTEGER, Theater VARCHAR, Strasse VARCHAR, Ort VARCHAR, FFANr VARCHAR); \
                 INSERT INTO gen_kunde VALUES {}; \
                 CREATE TABLE gen_a {columns}; INSERT INTO gen_a VALUES {}; \
                 CREATE TABLE gen_b {columns}; INSERT INTO gen_b VALUES {};",
                theaters.join(", "),
                a.join(", "),
                b.join(", ")
            ))
            .unwrap();
        let mut references = ReferenceStore::default();
        for (name, table) in [("A", "gen_a"), ("B", "gen_b")] {
            references
                .set(ReferenceSource {
                    name: name.into(),
                    tables: vec![generated_flat(table, "Kino ID", "Kino Name", "FFA ID", "Straße", "Stadt")],
                })
                .unwrap();
        }
        reference::load(&connection, &references, None).unwrap();
        connection
    }

    /// The fill rows, candidates, and result, without the time of the run.
    fn dump(connection: &Connection) -> Vec<String> {
        let mut lines = texts(
            connection,
            "SELECT concat_ws('|', theater_id, name, street, city, current_ffa, status, reason, proposed_ffa, number_in_use) \
             FROM matchduck_fill ORDER BY theater_id",
        );
        lines.extend(texts(
            connection,
            "SELECT concat_ws('|', theater_id, rank, ffa_nr, verdict, score, number_status, ref_source, ref_id) \
             FROM matchduck_fill_candidates ORDER BY theater_id, rank",
        ));
        lines.extend(texts(connection, "SELECT concat_ws('|', theater_id, ffa_nr, origin) FROM matchduck_fill_result"));
        lines
    }

    fn check_invariants(connection: &Connection, definition: &FillDefinition) {
        let none = Vec::<String>::new();
        assert_eq!(
            texts(
                connection,
                "SELECT r.theater_id FROM matchduck_fill_result AS r JOIN matchduck_fill AS f \
                     ON lower(f.customer) = lower(r.customer) AND f.theater_id = r.theater_id \
                 WHERE f.current_ffa IS NOT NULL OR f.status NOT IN ('auto', 'review', 'none')"
            ),
            none,
            "a theater with a number is in the result"
        );
        assert_eq!(
            texts(
                connection,
                "SELECT CAST(r.ffa_nr AS VARCHAR) FROM matchduck_fill_result AS r \
                 WHERE (SELECT count(*) FROM matchduck_fill_result AS x \
                        WHERE lower(x.customer) = lower(r.customer) AND x.ffa_nr = r.ffa_nr) > 1 \
                    OR EXISTS (SELECT 1 FROM matchduck_fill AS f \
                               WHERE lower(f.customer) = lower(r.customer) AND f.current_ffa = r.ffa_nr) \
                 GROUP BY r.ffa_nr HAVING count(*) FILTER (WHERE r.origin = 'manual') = 0"
            ),
            none,
            "a number goes to a second theater without a person accepting it"
        );
        assert_eq!(
            texts(
                connection,
                "SELECT f.theater_id FROM matchduck_fill AS f \
                     LEFT JOIN matchduck_reference_numbers AS n ON n.ffa_nr = f.proposed_ffa \
                 WHERE f.status = 'auto' AND (f.proposed_ffa IS NULL OR f.current_ffa IS NOT NULL \
                     OR n.status IS NULL OR n.status = 'disputed' \
                     OR EXISTS (SELECT 1 FROM matchduck_fill AS g \
                                WHERE lower(g.customer) = lower(f.customer) AND g.current_ffa = f.proposed_ffa) \
                     OR EXISTS (SELECT 1 FROM matchduck_fill AS g \
                                WHERE lower(g.customer) = lower(f.customer) AND g.theater_id <> f.theater_id \
                                  AND g.status = 'auto' AND g.proposed_ffa = f.proposed_ffa))"
            ),
            none,
            "an automatic fill with a disputed, held, or shared number"
        );
        let counts = customer_summary(connection, definition).unwrap().counts;
        assert_eq!(
            counts.has_number + counts.differs + counts.auto + counts.review + counts.none,
            counts.theaters,
            "{counts:?}"
        );
    }

    #[test]
    fn invariants_hold_over_a_few_hundred_generated_theaters_before_and_after_decisions() {
        let connection = generated(300);
        let mut store = FillStore::default();
        store.set("Gen", generated_customer()).unwrap();

        let summary = run(&connection, &store.customers[0]).unwrap();

        let counts = &summary.counts;
        assert_eq!(counts.theaters, 300);
        assert!(
            [counts.has_number, counts.differs, counts.auto, counts.review, counts.none].iter().all(|count| *count > 0),
            "{counts:?}"
        );
        assert!(!texts(&connection, "SELECT theater_id FROM matchduck_fill WHERE reason LIKE '%disputes the number%'").is_empty());
        assert!(!texts(&connection, "SELECT theater_id FROM matchduck_fill WHERE reason LIKE '%would get it as well%'").is_empty());
        check_invariants(&connection, &store.customers[0]);
        let first = dump(&connection);

        let review = rows(&connection, "gen", Some(FillStatus::Review), 1000).unwrap();
        for (index, row) in review.iter().enumerate() {
            let Some(number) = row.proposed_ffa else { continue };
            let accept = DecisionChange::Accept { ffa_nr: number };
            let definition = match index % 4 {
                0 => decide(&connection, &mut store, "gen", &row.theater_id, accept).unwrap(),
                1 => match assistant_decide(&connection, &mut store, "gen", &row.theater_id, accept, "Same venue.") {
                    Ok(definition) => definition,
                    Err(_) => continue,
                },
                2 => decide(&connection, &mut store, "gen", &row.theater_id, DecisionChange::Reject).unwrap(),
                _ => continue,
            };
            mirror_decisions(&connection, &definition).unwrap();
        }
        let auto = rows(&connection, "gen", Some(FillStatus::Auto), 1000).unwrap();
        for row in auto.iter().step_by(5) {
            let definition = decide(&connection, &mut store, "gen", &row.theater_id, DecisionChange::Reject).unwrap();
            mirror_decisions(&connection, &definition).unwrap();
        }
        assert!(store.customers[0].decisions.values().any(|decided| decided.by == DecidedBy::Assistant));
        check_invariants(&connection, &store.customers[0]);
        let decided = dump(&connection);
        assert_ne!(decided, first);

        run(&connection, &store.customers[0]).unwrap();

        assert_eq!(dump(&connection), decided);
        check_invariants(&connection, &store.customers[0]);
    }

    #[test]
    fn a_name_says_closed_only_with_the_marker_as_a_word_of_its_own() {
        for name in [
            "Roxy (geschlossen)",
            "Roxy(GESCHLOSSEN!)",
            "Roxy geschl.",
            "Roxy geschl",
            "Roxy /geschlossen)",
            "Roxy - closed",
            "geschlossen",
        ] {
            assert!(name_says_closed(name), "{name}");
        }
        for name in ["Roxy", "Geschlossene Gesellschaft", "Ungeschlossen", "Enclosed Cinema", "Closedown"] {
            assert!(!name_says_closed(name), "{name}");
        }
    }

    #[test]
    fn closed_theaters_are_left_alone_by_name_or_flag_with_or_without_a_number() {
        let connection = database();
        connection
            .execute_batch(
                "ALTER TABLE tobis_Theater ADD COLUMN Geschlossen BOOLEAN; \
                 UPDATE tobis_Theater SET Geschlossen = TheaterID IN (102, 112); \
                 UPDATE tobis_Theater SET Theater = 'Scala-Studio Filmtheater (geschlossen)' WHERE TheaterID = 101;",
            )
            .unwrap();
        let mut store = FillStore::default();
        store.set("TOBIS", tobis_source()).unwrap();

        let summary = run(&connection, &store.customers[0]).unwrap();

        let closed: Vec<String> = lines(&connection)
            .into_iter()
            .filter(|line| line.split(' ').nth(1) == Some("closed"))
            .collect();
        assert_eq!(
            closed,
            [
                format!("101 closed - | {CLOSED_BY_NAME}"),
                format!("102 closed - | {CLOSED_BY_FLAG}"),
                format!("112 closed - | {CLOSED_BY_FLAG}"),
            ]
        );
        let counts = &summary.counts;
        assert_eq!(
            [
                counts.theaters,
                counts.closed,
                counts.has_number,
                counts.differs,
                counts.auto,
                counts.review,
                counts.none,
                counts.to_fill
            ],
            [15, 3, 1, 2, 0, 7, 2, 0]
        );
        assert_eq!(summary.check, SelfCheck { known: 3, correct: 0, wrong: 1, undecided: 2 });
        assert!(result(&connection).is_empty());
        assert!(row(&connection, "TOBIS", "101").unwrap().candidates.is_empty());

        let error = decide(&connection, &mut store, "tobis", "101", DecisionChange::Accept { ffa_nr: 1004 })
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            "Theater 101 is marked as closed in the data of TOBIS; matchduck leaves closed theaters alone."
        );
    }
}

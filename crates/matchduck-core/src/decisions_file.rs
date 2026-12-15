//! The decisions file: one customer's decisions and assessments as JSON, each with the theater of
//! the last run it was made about, and the numbers the script sets. Saving needs a run. Loading
//! checks each entry against the theater of the last run here, applies it by a mode, and reports
//! what it skipped, where the runs differ, and where the script's numbers differ from the file's.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use duckdb::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::backup::TIME_FORMAT;
use crate::error::{Error, Result};
use crate::file_import::sanitize_name;
use crate::fill::{
    self, Assessment, Decided, Decision, FILL_TABLE, FillCustomer, FillDefinition, FillStatus, FillStore, RESULT_VIEW,
    RUNS_TABLE,
};
use crate::json_file;
use crate::reference::{IssueSide, describe};
use crate::theater_source::TheaterSource;

const KIND: &str = "matchduckDecisions";
const FORMAT: u64 = 1;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionsFile {
    pub kind: String,
    pub format: u64,
    pub app_version: String,
    pub saved_at: String,
    pub customer: String,
    pub source: TheaterSource,
    /// When the run the file was saved from started, UTC.
    pub ran_at: String,
    pub reference_stamp: Option<String>,
    pub run_stamp: Option<String>,
    #[serde(default)]
    pub decisions: BTreeMap<String, Entry<Decided>>,
    #[serde(default)]
    pub assessments: BTreeMap<String, Entry<Assessment>>,
    /// The customer's rows of `matchduck_fill_result`.
    #[serde(default)]
    pub result: Vec<ResultRow>,
}

/// A decision or an assessment with the theater it was made about; None when the last run didn't read it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry<T> {
    #[serde(flatten)]
    pub entry: T,
    #[serde(default)]
    pub theater: Option<Place>,
}

/// A theater's name and address as the run read them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Place {
    pub name: Option<String>,
    pub street: Option<String>,
    pub postal_code: Option<String>,
    pub city: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultRow {
    pub theater_id: String,
    pub ffa_nr: u32,
    /// `auto`, `manual`, or `assistant`, as in `matchduck_fill_result`.
    pub origin: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub file: PathBuf,
    pub decisions: u64,
    pub assessments: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LoadMode {
    /// Changes nothing.
    Preview,
    /// The file's entry replaces the local one.
    FileWins,
    /// The file's entry is added only where there is no local one.
    KeepMine,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadCounts {
    pub in_file: u64,
    pub new: u64,
    /// Equal to the local entry, ignoring `at`.
    pub same: u64,
    pub conflicts: u64,
    pub skipped: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum What {
    Decision,
    Assessment,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    pub theater_id: String,
    pub what: What,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultDifference {
    pub theater_id: String,
    pub name: String,
    pub in_file: Option<u32>,
    pub here: Option<u32>,
}

/// What [`apply`] did, or would do for [`LoadMode::Preview`].
#[derive(Debug, Default)]
pub struct Applied {
    pub decisions: LoadCounts,
    pub assessments: LoadCounts,
    pub skipped: Vec<Skipped>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadReport {
    pub customer: String,
    pub saved_at: String,
    pub mode: LoadMode,
    pub decisions: LoadCounts,
    pub assessments: LoadCounts,
    pub skipped: Vec<Skipped>,
    /// One sentence each, when the app version, the reference, or the run differs from the file's.
    pub warnings: Vec<String>,
    /// Where the script's number differs from the file's `result` after the load; for a preview,
    /// as it would be after [`LoadMode::FileWins`].
    pub result_differences: Vec<ResultDifference>,
    pub customer_summary: FillCustomer,
}

/// A theater of the last run as the checks need it.
struct Theater {
    place: Place,
    current: Option<i64>,
    status: FillStatus,
}

pub(crate) struct Run {
    pub(crate) ran_at: String,
    pub(crate) reference_stamp: Option<String>,
    pub(crate) run_stamp: Option<String>,
}

/// `<customer>_decisions_<yyyy-mm-dd>.json`.
pub fn file_name(customer: &str, now: DateTime<Utc>) -> Result<String> {
    let name = sanitize_name(customer);
    if name.is_empty() {
        return Err(Error::Match(format!(
            "The customer name {customer:?} gives no file name. Give the customer a name with letters or digits."
        )));
    }
    Ok(format!("{name}_decisions_{}.json", now.format("%Y-%m-%d")))
}

/// Writes the decisions file of `customer` into `directory` under [`file_name`].
pub fn save_into(
    connection: &Connection,
    store: &FillStore,
    customer: &str,
    directory: &Path,
    now: DateTime<Utc>,
) -> Result<Saved> {
    if !directory.is_dir() {
        return Err(Error::Match(format!(
            "The folder {} doesn't exist. Choose an existing folder for the decisions file.",
            directory.display()
        )));
    }
    let index = store.position(customer).ok_or_else(|| fill::no_customer(customer))?;
    let definition = &store.customers[index];
    save(connection, definition, &directory.join(file_name(&definition.name, now)?), now)
}

/// Writes the customer's decisions file to `path`, replacing a file of that name.
pub fn save(connection: &Connection, definition: &FillDefinition, path: &Path, now: DateTime<Utc>) -> Result<Saved> {
    let name = definition.name.as_str();
    let run = last_run(connection, name)?.ok_or_else(|| {
        Error::Match(format!("There is no fill run for {name}. Run the fill, then save its decisions."))
    })?;
    let (decisions, assessments) = entries(connection, definition)?;
    let file = DecisionsFile {
        kind: KIND.to_owned(),
        format: FORMAT,
        app_version: APP_VERSION.to_owned(),
        saved_at: now.format(TIME_FORMAT).to_string(),
        customer: name.to_owned(),
        source: definition.source.clone(),
        ran_at: run.ran_at,
        reference_stamp: run.reference_stamp,
        run_stamp: run.run_stamp,
        decisions,
        assessments,
        result: result_rows(connection, name)?,
    };
    json_file::save(path, &file)?;
    Ok(Saved {
        file: path.to_path_buf(),
        decisions: file.decisions.len() as u64,
        assessments: file.assessments.len() as u64,
    })
}

/// The customer's decisions and assessments, each with its theater of the last run.
pub(crate) fn entries(
    connection: &Connection,
    definition: &FillDefinition,
) -> Result<(BTreeMap<String, Entry<Decided>>, BTreeMap<String, Entry<Assessment>>)> {
    let theaters = theaters(connection, &definition.name)?;
    let with_theater = |theater_id: &str| theaters.get(theater_id).map(|theater| theater.place.clone());
    let decisions = definition
        .decisions
        .iter()
        .map(|(theater_id, decided)| {
            (theater_id.clone(), Entry { entry: decided.clone(), theater: with_theater(theater_id) })
        })
        .collect();
    let assessments = definition
        .assessments
        .iter()
        .map(|(theater_id, assessment)| {
            (theater_id.clone(), Entry { entry: assessment.clone(), theater: with_theater(theater_id) })
        })
        .collect();
    Ok((decisions, assessments))
}

/// Reads a decisions file; refuses a file of another kind or of a newer format.
pub fn read(path: &Path) -> Result<DecisionsFile> {
    let text = fs::read_to_string(path).map_err(Error::io(format!("reading {}", path.display())))?;
    let not_ours = || {
        Error::Match(format!(
            "{} isn't a decisions file of matchduck. Choose a file named like TOBIS_decisions_2026-12-11.json.",
            path.display()
        ))
    };
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| not_ours())?;
    if value.get("kind").and_then(Value::as_str) != Some(KIND) {
        return Err(not_ours());
    }
    let format = value.get("format").and_then(Value::as_u64).unwrap_or_default();
    if format > FORMAT {
        return Err(Error::Match(format!(
            "{} has format {format}, which this matchduck doesn't know. Install the matchduck that saved it, then load \
             the file again.",
            path.display()
        )));
    }
    serde_json::from_value(value).map_err(|error| {
        Error::Match(format!(
            "{} is a damaged decisions file ({error}). Save the decisions again where they were made, and load the new file.",
            path.display()
        ))
    })
}

/// Applies `file` to its customer in `store` by `mode`, saves the store with `save_store` unless it is a
/// preview, mirrors the decisions, and reports. Refuses a customer that isn't here or has no run.
pub fn load(
    connection: &Connection,
    store: &mut FillStore,
    file: &DecisionsFile,
    mode: LoadMode,
    save_store: impl FnOnce(&FillStore) -> Result<()>,
) -> Result<LoadReport> {
    let customer = file.customer.trim();
    let open_first = format!("Open the package of {customer} first, then load its decisions.");
    let index = store
        .position(customer)
        .ok_or_else(|| Error::Match(format!("There is no fill for {customer} here. {open_first}")))?;
    let name = store.customers[index].name.clone();
    let Some(run) = last_run(connection, &name)? else {
        return Err(Error::Match(format!("{name} has no fill run here. {open_first}")));
    };
    let applied = apply(connection, &mut store.customers[index], &file.decisions, &file.assessments, mode)?;
    let definition = &store.customers[index];
    let after = if mode == LoadMode::Preview {
        let mut after = definition.clone();
        apply(connection, &mut after, &file.decisions, &file.assessments, LoadMode::FileWins)?;
        after
    } else {
        definition.clone()
    };
    let here = fill::result_with(connection, &after)?;
    let theaters = theaters(connection, &name)?;
    let mut warnings = Vec::new();
    if file.app_version != APP_VERSION {
        warnings.push(format!(
            "The file was saved by matchduck {}; this is matchduck {APP_VERSION}.",
            file.app_version
        ));
    }
    if file.reference_stamp != run.reference_stamp {
        warnings.push(
            "The last run here read another reference than the run the file was saved from, so the automatic fills \
             may differ."
                .to_owned(),
        );
    }
    if file.run_stamp != run.run_stamp {
        warnings.push(
            "The last run here read other theaters, or decided them otherwise, than the run the file was saved from, \
             so the automatic fills may differ."
                .to_owned(),
        );
    }
    let customer_summary = if mode == LoadMode::Preview {
        fill::customer_summary(connection, definition)?
    } else {
        crate::database::in_transaction(connection, || {
            fill::mirror_decisions_in_transaction(connection, definition)?;
            let summary = fill::customer_summary(connection, definition)?;
            save_store(store)?;
            Ok(summary)
        })?
    };
    Ok(LoadReport {
        customer: name,
        saved_at: file.saved_at.clone(),
        mode,
        decisions: applied.decisions,
        assessments: applied.assessments,
        skipped: applied.skipped,
        warnings,
        result_differences: result_differences(file, &here, &theaters),
        customer_summary,
    })
}

/// Checks each entry against the customer's last run and applies it to `definition` by `mode`. An
/// entry keeps its `by`, `confirmed`, `note`, and `at`; a preview changes nothing.
pub fn apply(
    connection: &Connection,
    definition: &mut FillDefinition,
    decisions: &BTreeMap<String, Entry<Decided>>,
    assessments: &BTreeMap<String, Entry<Assessment>>,
    mode: LoadMode,
) -> Result<Applied> {
    let theaters = theaters(connection, &definition.name)?;
    let customer = definition.name.clone();
    let mut skipped = Vec::new();
    let decisions = merge(
        &mut definition.decisions,
        decisions,
        mode,
        What::Decision,
        &mut skipped,
        |theater_id, decided| {
            let theater = check_theater(&customer, theater_id, &theaters, decided.theater.as_ref())?;
            match decided.entry.decision {
                Decision::Accept { ffa_nr } => {
                    fill::check_accept(&customer, theater_id, theater.current, theater.status, ffa_nr)
                        .map_err(|error| error.to_string())
                }
                Decision::Reject | Decision::Suggest { .. } => Ok(()),
            }
        },
        |mine, theirs| Decided { at: None, ..mine.clone() } == Decided { at: None, ..theirs.clone() },
    );
    let assessments = merge(
        &mut definition.assessments,
        assessments,
        mode,
        What::Assessment,
        &mut skipped,
        |theater_id, assessment| {
            check_theater(&customer, theater_id, &theaters, assessment.theater.as_ref()).map(|_| ())
        },
        |mine, theirs| Assessment { at: None, ..mine.clone() } == Assessment { at: None, ..theirs.clone() },
    );
    Ok(Applied { decisions, assessments, skipped })
}

fn merge<T: Clone>(
    local: &mut BTreeMap<String, T>,
    file: &BTreeMap<String, Entry<T>>,
    mode: LoadMode,
    what: What,
    skipped: &mut Vec<Skipped>,
    check: impl Fn(&str, &Entry<T>) -> std::result::Result<(), String>,
    same: impl Fn(&T, &T) -> bool,
) -> LoadCounts {
    let mut counts = LoadCounts { in_file: file.len() as u64, ..LoadCounts::default() };
    for (theater_id, entry) in file {
        if let Err(reason) = check(theater_id, entry) {
            counts.skipped += 1;
            skipped.push(Skipped { theater_id: theater_id.clone(), what, reason });
            continue;
        }
        let replace = match local.get(theater_id) {
            None => {
                counts.new += 1;
                mode != LoadMode::Preview
            }
            Some(mine) if same(mine, &entry.entry) => {
                counts.same += 1;
                false
            }
            Some(_) => {
                counts.conflicts += 1;
                mode == LoadMode::FileWins
            }
        };
        if replace {
            local.insert(theater_id.clone(), entry.entry.clone());
        }
    }
    counts
}

/// The theater of the last run, when it is the one the file's entry was made about.
fn check_theater<'a>(
    customer: &str,
    theater_id: &str,
    theaters: &'a HashMap<String, Theater>,
    in_file: Option<&Place>,
) -> std::result::Result<&'a Theater, String> {
    let words = |place: &Place| {
        let text = |field: &Option<String>| field.clone().unwrap_or_default();
        describe(&IssueSide {
            source: String::new(),
            id: theater_id.to_owned(),
            name: text(&place.name),
            street: text(&place.street),
            postal_code: text(&place.postal_code),
            city: text(&place.city),
            ffa: String::new(),
        })
    };
    match (theaters.get(theater_id), in_file) {
        (Some(theater), Some(place)) if same_place(&theater.place, place) => Ok(theater),
        (Some(theater), Some(place)) => Err(format!(
            "Theater {theater_id} is {} here and was {} in the file.",
            words(&theater.place),
            words(place)
        )),
        (Some(theater), None) => Err(format!(
            "Theater {theater_id} is {} here and wasn't in the run the file was saved from.",
            words(&theater.place)
        )),
        (None, Some(place)) => Err(format!(
            "Theater {theater_id} was {} in the file and isn't in the last run of {customer} here.",
            words(place)
        )),
        (None, None) => Err(format!(
            "Theater {theater_id} isn't in the last run of {customer} here, nor in the run the file was saved from."
        )),
    }
}

/// The four fields trimmed and without case; None and an empty text are equal.
fn same_place(here: &Place, in_file: &Place) -> bool {
    let fields = |place: &Place| {
        [&place.name, &place.street, &place.postal_code, &place.city]
            .map(|field| field.as_deref().unwrap_or_default().trim().to_lowercase())
    };
    fields(here) == fields(in_file)
}

fn result_differences(
    file: &DecisionsFile,
    here: &BTreeMap<String, u32>,
    theaters: &HashMap<String, Theater>,
) -> Vec<ResultDifference> {
    let in_file: HashMap<&str, u32> = file.result.iter().map(|row| (row.theater_id.as_str(), row.ffa_nr)).collect();
    let ids: BTreeSet<&str> = in_file.keys().copied().chain(here.keys().map(String::as_str)).collect();
    let mut differences: Vec<ResultDifference> = ids
        .into_iter()
        .filter(|id| in_file.get(id) != here.get(*id))
        .map(|id| {
            let name = theaters
                .get(id)
                .map(|theater| &theater.place)
                .or_else(|| file.decisions.get(id).and_then(|entry| entry.theater.as_ref()))
                .and_then(|place| place.name.clone())
                .unwrap_or_default();
            ResultDifference { theater_id: id.to_owned(), name, in_file: in_file.get(id).copied(), here: here.get(id).copied() }
        })
        .collect();
    differences.sort_by_key(|difference| {
        (difference.theater_id.parse::<i64>().map_or((1, 0), |id| (0, id)), difference.theater_id.clone())
    });
    differences
}

pub(crate) fn last_run(connection: &Connection, customer: &str) -> Result<Option<Run>> {
    if !fill::tables_exist(connection)? {
        return Ok(None);
    }
    let mut statement = connection.prepare(&format!(
        "SELECT strftime(ran_at, '{TIME_FORMAT}'), reference_stamp, run_stamp FROM {RUNS_TABLE} \
         WHERE lower(customer) = lower(?)"
    ))?;
    let run = statement
        .query_map(params![customer], |row| {
            Ok(Run { ran_at: row.get(0)?, reference_stamp: row.get(1)?, run_stamp: row.get(2)? })
        })?
        .next()
        .transpose()?;
    Ok(run)
}

fn theaters(connection: &Connection, customer: &str) -> Result<HashMap<String, Theater>> {
    if !fill::tables_exist(connection)? {
        return Ok(HashMap::new());
    }
    let mut statement = connection.prepare(&format!(
        "SELECT theater_id, name, street, postal_code, city, current_ffa, status FROM {FILL_TABLE} \
         WHERE lower(customer) = lower(?)"
    ))?;
    let theaters = statement
        .query_map(params![customer], |row| {
            Ok((
                row.get::<_, String>(0)?,
                Theater {
                    place: Place { name: row.get(1)?, street: row.get(2)?, postal_code: row.get(3)?, city: row.get(4)? },
                    current: row.get(5)?,
                    status: FillStatus::parse(&row.get::<_, String>(6)?),
                },
            ))
        })?
        .collect::<duckdb::Result<HashMap<_, _>>>()?;
    Ok(theaters)
}

fn result_rows(connection: &Connection, customer: &str) -> Result<Vec<ResultRow>> {
    let mut statement = connection.prepare(&format!(
        "SELECT theater_id, ffa_nr, origin FROM {RESULT_VIEW} WHERE lower(customer) = lower(?) \
         ORDER BY TRY_CAST(theater_id AS BIGINT) NULLS LAST, theater_id"
    ))?;
    let rows = statement
        .query_map(params![customer], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, row.get::<_, String>(2)?))
        })?
        .collect::<duckdb::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(theater_id, number, origin)| {
            Some(ResultRow { theater_id, ffa_nr: u32::try_from(number).ok()?, origin })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    use crate::fill::tests::{database, sharc, tobis_source};
    use crate::fill::{AssessmentChange, AssessmentVerdict, DecidedBy, DecisionChange};
    use crate::reference::{self, ReferenceStore};

    const RUN_WARNING: &str = "The last run here read other theaters, or decided them otherwise, than the run the file \
                               was saved from, so the automatic fills may differ.";

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 11, 14, 32, 5).unwrap()
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("matchduck-decisions-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn ran(connection: &Connection) -> FillStore {
        let mut store = FillStore::default();
        store.set("TOBIS", tobis_source()).unwrap();
        fill::run(connection, &store.customers[0]).unwrap();
        store
    }

    fn decide(connection: &Connection, store: &mut FillStore, theater_id: &str, change: DecisionChange) {
        let definition = fill::decide(connection, store, "TOBIS", theater_id, change).unwrap();
        fill::mirror_decisions(connection, &definition).unwrap();
    }

    /// Runs the fill, accepts 103 and 105, rejects 104, and assesses 113.
    fn decided(connection: &Connection) -> FillStore {
        let mut store = ran(connection);
        decide(connection, &mut store, "103", DecisionChange::Accept { ffa_nr: 2002 });
        decide(connection, &mut store, "104", DecisionChange::Reject);
        decide(connection, &mut store, "105", DecisionChange::Accept { ffa_nr: 3002 });
        let change = AssessmentChange { verdict: AssessmentVerdict::ReferenceRight, note: Some("Checked by phone.".into()) };
        let definition = fill::assess(connection, &mut store, "TOBIS", "113", Some(change)).unwrap();
        fill::mirror_decisions(connection, &definition).unwrap();
        store
    }

    fn saved(connection: &Connection, store: &FillStore, dir: &Path) -> PathBuf {
        let path = dir.join("TOBIS_decisions_2026-12-11.json");
        save(connection, &store.customers[0], &path, now()).unwrap();
        path
    }

    fn cleared(connection: &Connection, store: &mut FillStore) {
        store.customers[0].decisions.clear();
        store.customers[0].assessments.clear();
        fill::mirror_decisions(connection, &store.customers[0]).unwrap();
    }

    fn rerun(connection: &Connection, store: &FillStore) {
        fill::run(connection, &store.customers[0]).unwrap();
    }

    fn loaded(connection: &Connection, store: &mut FillStore, path: &Path, mode: LoadMode) -> Result<LoadReport> {
        load(connection, store, &read(path)?, mode, |_| Ok(()))
    }

    /// `[inFile, new, same, conflicts, skipped]`.
    fn counts(counts: LoadCounts) -> [u64; 5] {
        [counts.in_file, counts.new, counts.same, counts.conflicts, counts.skipped]
    }

    fn difference(theater_id: &str, name: &str, in_file: Option<u32>, here: Option<u32>) -> ResultDifference {
        ResultDifference { theater_id: theater_id.into(), name: name.into(), in_file, here }
    }

    fn texts(connection: &Connection, sql: &str) -> Vec<String> {
        let mut statement = connection.prepare(sql).unwrap();
        statement.query_map([], |row| row.get(0)).unwrap().collect::<duckdb::Result<_>>().unwrap()
    }

    #[test]
    fn a_saved_file_brings_back_every_decision_and_assessment_with_its_time() {
        let connection = database();
        let mut store = decided(&connection);
        let dir = scratch("restore");
        let path = saved(&connection, &store, &dir);
        let before = serde_json::to_value(&store).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("{\n  \"kind\": \"matchduckDecisions\""), "{text}");
        let file: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            [&file["format"], &file["appVersion"], &file["savedAt"], &file["customer"]],
            [&json!(1), &json!(APP_VERSION), &json!("2026-12-11T14:32:05Z"), &json!("TOBIS")]
        );
        assert_eq!(file["runStamp"], json!(fill::customer_summary(&connection, &store.customers[0]).unwrap().run_stamp));
        assert!(file["runStamp"].as_str().unwrap().starts_with("15:"));
        assert_eq!(
            file["decisions"]["103"]["theater"],
            json!({ "name": "Atelier", "street": "Bolzstr. 4", "postalCode": "70173", "city": "Stuttgart" })
        );
        assert_eq!([&file["decisions"]["103"]["kind"], &file["decisions"]["103"]["ffaNr"]], [&json!("accept"), &json!(2002)]);
        assert_eq!(file["assessments"]["113"]["verdict"], json!("referenceRight"));
        assert_eq!(
            file["result"],
            json!([
                { "theaterId": "101", "ffaNr": 1004, "origin": "auto" },
                { "theaterId": "102", "ffaNr": 2001, "origin": "auto" },
                { "theaterId": "103", "ffaNr": 2002, "origin": "manual" },
                { "theaterId": "105", "ffaNr": 3002, "origin": "manual" },
            ])
        );

        cleared(&connection, &mut store);
        let report = loaded(&connection, &mut store, &path, LoadMode::FileWins).unwrap();

        assert_eq!(serde_json::to_value(&store).unwrap(), before);
        assert_eq!(counts(report.decisions), [3, 3, 0, 0, 0]);
        assert_eq!(counts(report.assessments), [1, 1, 0, 0, 0]);
        assert!(report.skipped.is_empty() && report.warnings.is_empty() && report.result_differences.is_empty());
        assert_eq!((report.customer_summary.counts.accepted, report.customer_summary.counts.assessed), (2, 1));
        assert_eq!(report.saved_at, "2026-12-11T14:32:05Z");
        let again = loaded(&connection, &mut store, &path, LoadMode::FileWins).unwrap();
        assert_eq!(counts(again.decisions), [3, 0, 3, 0, 0]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_preview_changes_neither_fill_json_nor_the_tables() {
        let connection = database();
        let mut store = decided(&connection);
        let dir = scratch("preview");
        let path = saved(&connection, &store, &dir);
        cleared(&connection, &mut store);
        decide(&connection, &mut store, "101", DecisionChange::Reject);
        let before = serde_json::to_value(&store).unwrap();
        let tables = || {
            [
                "SELECT theater_id || ' ' || kind FROM matchduck_fill_decisions ORDER BY 1",
                "SELECT theater_id || ' ' || verdict FROM matchduck_fill_assessments ORDER BY 1",
                "SELECT theater_id || ' ' || ffa_nr FROM matchduck_fill_result ORDER BY 1",
            ]
            .map(|sql| texts(&connection, sql))
        };
        let tables_before = tables();

        let report = loaded(&connection, &mut store, &path, LoadMode::Preview).unwrap();

        assert_eq!(serde_json::to_value(&store).unwrap(), before);
        assert_eq!(tables(), tables_before);
        assert_eq!(counts(report.decisions), [3, 3, 0, 0, 0]);
        assert_eq!(report.mode, LoadMode::Preview);
        assert_eq!(report.customer_summary.counts.accepted, 0);
        // As after fileWins: the local reject of 101 stays, since the file has no entry for it.
        assert_eq!(report.result_differences, [difference("101", "Scala-Studio Filmtheater", Some(1004), None)]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_conflict_goes_to_the_file_or_stays_local_by_the_mode() {
        let connection = database();
        let mut store = decided(&connection);
        let dir = scratch("conflict");
        let path = saved(&connection, &store, &dir);
        let from_file = store.customers[0].decisions["103"].clone();
        decide(&connection, &mut store, "103", DecisionChange::Reject);
        let mine = store.customers[0].decisions["103"].clone();

        let kept = loaded(&connection, &mut store, &path, LoadMode::KeepMine).unwrap();

        assert_eq!(counts(kept.decisions), [3, 0, 2, 1, 0]);
        assert_eq!(store.customers[0].decisions["103"], mine);
        assert_eq!(kept.result_differences, [difference("103", "Atelier", Some(2002), None)]);

        let won = loaded(&connection, &mut store, &path, LoadMode::FileWins).unwrap();

        assert_eq!(counts(won.decisions), [3, 0, 2, 1, 0]);
        assert_eq!(store.customers[0].decisions["103"], from_file);
        assert_eq!(fill::row(&connection, "TOBIS", "103").unwrap().decision, Some(from_file));
        assert!(won.result_differences.is_empty());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_entry_for_a_theater_that_changed_in_the_dump_is_skipped_and_the_others_apply() {
        let connection = database();
        let mut store = decided(&connection);
        let dir = scratch("renamed");
        let path = saved(&connection, &store, &dir);
        let stamp = fill::customer_summary(&connection, &store.customers[0]).unwrap().run_stamp;
        rerun(&connection, &store);
        assert_eq!(fill::customer_summary(&connection, &store.customers[0]).unwrap().run_stamp, stamp);
        connection
            .execute_batch("UPDATE tobis_Theater SET Theater = 'Atelier am Bollwerk' WHERE TheaterID = 103")
            .unwrap();
        rerun(&connection, &store);
        cleared(&connection, &mut store);

        let report = loaded(&connection, &mut store, &path, LoadMode::FileWins).unwrap();

        assert_eq!(
            report.skipped,
            [Skipped {
                theater_id: "103".into(),
                what: What::Decision,
                reason: "Theater 103 is Atelier am Bollwerk, Bolzstr. 4, 70173 Stuttgart here and was Atelier, \
                         Bolzstr. 4, 70173 Stuttgart in the file."
                    .into(),
            }]
        );
        assert_eq!(counts(report.decisions), [3, 2, 0, 0, 1]);
        assert_eq!(store.customers[0].decisions.keys().collect::<Vec<_>>(), ["104", "105"]);
        assert_eq!(counts(report.assessments), [1, 1, 0, 0, 0]);
        assert_eq!(report.warnings, [RUN_WARNING]);
        assert_eq!(report.result_differences, [difference("103", "Atelier am Bollwerk", Some(2002), None)]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_accept_for_a_theater_that_has_a_number_now_is_skipped() {
        let connection = database();
        let mut store = decided(&connection);
        let dir = scratch("numbered");
        let path = saved(&connection, &store, &dir);
        connection.execute_batch("UPDATE tobis_Theater SET FFANr = 2002 WHERE TheaterID = 103").unwrap();
        rerun(&connection, &store);
        cleared(&connection, &mut store);

        let report = loaded(&connection, &mut store, &path, LoadMode::FileWins).unwrap();

        assert_eq!(
            report.skipped,
            [Skipped {
                theater_id: "103".into(),
                what: What::Decision,
                reason: "Theater 103 already has FFA number 2002; matchduck never overwrites a number.".into(),
            }]
        );
        assert!(!store.customers[0].decisions.contains_key("103"));
        assert_eq!(counts(report.decisions), [3, 2, 0, 0, 1]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_assistants_unconfirmed_accept_stays_unconfirmed_after_loading() {
        let connection = database();
        let mut store = ran(&connection);
        let note = "Same building, the operator's name.";
        let definition =
            fill::assistant_decide(&connection, &mut store, "TOBIS", "103", DecisionChange::Accept { ffa_nr: 2002 }, note)
                .unwrap();
        fill::mirror_decisions(&connection, &definition).unwrap();
        let dir = scratch("assistant");
        let path = saved(&connection, &store, &dir);
        let before = store.customers[0].decisions["103"].clone();
        cleared(&connection, &mut store);

        let report = loaded(&connection, &mut store, &path, LoadMode::KeepMine).unwrap();

        let after = &store.customers[0].decisions["103"];
        assert_eq!(*after, before);
        assert_eq!((after.by, after.confirmed, after.note.as_deref()), (DecidedBy::Assistant, false, Some(note)));
        assert_eq!(report.customer_summary.counts.to_fill_assistant, 1);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_file_of_another_customer_a_newer_format_or_a_customer_without_a_run_is_refused() {
        let connection = database();
        let mut store = decided(&connection);
        let dir = scratch("refused");
        let path = saved(&connection, &store, &dir);
        let file: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let changed = |name: &str, key: &str, value: Value| {
            let mut file = file.clone();
            file[key] = value;
            let path = dir.join(name);
            fs::write(&path, serde_json::to_string(&file).unwrap()).unwrap();
            path
        };
        let other = changed("other.json", "customer", json!("Kinopolis"));
        let newer = changed("newer.json", "format", json!(2));
        let foreign = changed("foreign.json", "kind", json!("matchduckReference"));

        let mut error = |connection: &Connection, path: &Path| {
            loaded(connection, &mut store, path, LoadMode::FileWins).unwrap_err().to_string()
        };
        assert_eq!(
            error(&connection, &other),
            "There is no fill for Kinopolis here. Open the package of Kinopolis first, then load its decisions."
        );
        assert_eq!(
            error(&connection, &newer),
            format!(
                "{} has format 2, which this matchduck doesn't know. Install the matchduck that saved it, then load \
                 the file again.",
                newer.display()
            )
        );
        assert_eq!(
            error(&connection, &foreign),
            format!(
                "{} isn't a decisions file of matchduck. Choose a file named like TOBIS_decisions_2026-12-11.json.",
                foreign.display()
            )
        );
        assert_eq!(
            error(&database(), &path),
            "TOBIS has no fill run here. Open the package of TOBIS first, then load its decisions."
        );
        assert_eq!(
            save(&database(), &store.customers[0], &path, now()).unwrap_err().to_string(),
            "There is no fill run for TOBIS. Run the fill, then save its decisions."
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_changed_reference_is_a_warning_and_a_lost_automatic_fill_is_a_result_difference() {
        let connection = database();
        let store = ran(&connection);
        let dir = scratch("reference");
        let path = saved(&connection, &store, &dir);
        connection.execute_batch("INSERT INTO sharc_kino VALUES (13, 'Lux', 'Am Markt 3', 'Bonn', '1004')").unwrap();
        let mut references = ReferenceStore::default();
        references.set(sharc()).unwrap();
        reference::load(&connection, &references, None).unwrap();
        rerun(&connection, &store);
        assert_eq!(fill::row(&connection, "TOBIS", "101").unwrap().status, FillStatus::Review);
        let mut store = store;

        let report = loaded(&connection, &mut store, &path, LoadMode::KeepMine).unwrap();

        assert_eq!(
            report.warnings,
            [
                "The last run here read another reference than the run the file was saved from, so the automatic \
                 fills may differ.",
                RUN_WARNING,
            ]
        );
        assert_eq!(report.result_differences, [difference("101", "Scala-Studio Filmtheater", Some(1004), None)]);
        fs::remove_dir_all(dir).ok();
    }
}

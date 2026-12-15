//! The details of one theater of a fill, for the person or the assistant who decides a hard
//! case: every column of the theater's own rows, the original rows of its candidates, who
//! else has each candidate's number and which differences involve it, near misses in the
//! reference, the customer's other theaters that look related, and the facts that stand out
//! in all of these. Reads only.

use std::collections::HashSet;

use address_match::{Place, PlaceKey, Verdict, compare};
use duckdb::types::Value as DuckValue;
use duckdb::{Connection, params};
use serde::Serialize;
use serde_json::Value;

use crate::catalog::{Catalog, Column, Table, quote_identifier};
use crate::detail_facts::{self, Fact};
use crate::error::{Error, Result};
use crate::fill::{self, FILL_TABLE, FillRow, FillStatus, FillStore, RESULT_VIEW, RUNS_TABLE};
use crate::matching::quote_literal;
use crate::reference::{
    self, ISSUES_TABLE, IssueAssessment, IssueKind, IssueSide, NUMBERS_TABLE, REFERENCE_TABLE, ReferenceStore,
    SOURCES_TABLE,
};
use crate::result_json;
use crate::theater_source::{TheaterSource, column_named, table_named, text};

const MAX_SOURCE_ROWS: usize = 10;
const MAX_NEAR_MISSES: usize = 10;
const MAX_OTHER_THEATERS: usize = 20;
/// A reference row that shares a block is a near miss from this name or street similarity on.
const NEAR_MISS_MIN: f64 = 0.5;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FillDetails {
    pub customer: String,
    pub theater_id: String,
    /// The theater's rows in the customer's tables.
    pub theater: SourceRows,
    /// The theater's row of the last run.
    pub row: FillRow,
    /// The original rows of each candidate, in the order of `row.candidates`.
    pub candidates: Vec<CandidateRows>,
    /// Who else has each candidate's number, once per number.
    pub numbers: Vec<NumberDetails>,
    /// Reference rows in the theater's town whose name or street comes close; best first.
    pub near_misses: Vec<NearMiss>,
    /// The customer's theaters that hold a candidate's number or look like the same place.
    pub other_theaters: Vec<OtherTheater>,
    /// What stands out in the theater's rows and in those of the holders of the candidates' numbers.
    pub facts: Vec<Fact>,
    /// The keys of the open differences between two cinemas that dispute a candidate's number, once
    /// each: what a review of this theater assesses besides deciding the row.
    pub blocking: Vec<String>,
}

/// The rows of a source table with one ID.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRows {
    pub table: Option<String>,
    /// How many rows have the ID; `rows` holds the first ten.
    pub total: u64,
    /// Each row as its parts: the table itself, and for a VS source its address and town.
    pub rows: Vec<Vec<RecordPart>>,
    /// Why the rows can't be shown, such as a deleted table.
    pub problem: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordPart {
    pub table: String,
    /// In table order, without NULL, empty text, and binary values.
    pub fields: Vec<Field>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub column: String,
    pub value: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateRows {
    pub ffa_nr: u32,
    pub source: String,
    pub id: String,
    pub source_rows: SourceRows,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NumberDetails {
    pub ffa_nr: u32,
    /// `confirmed`, `single`, or `disputed`; None when the reference no longer has the number.
    pub status: Option<String>,
    /// Every reference row with the number, sources in their order.
    pub holders: Vec<ReferenceCinema>,
    pub issues: Vec<NumberIssue>,
}

/// A reference row with its original rows in every table of its source, such as SHARC's hall sheet.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceCinema {
    #[serde(flatten)]
    pub cinema: IssueSide,
    pub rows: Vec<SourceRows>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NumberIssue {
    /// What `reference_details` and `reference_assess` take.
    pub key: String,
    pub kind: IssueKind,
    pub detail: String,
    /// False for a difference about one row, such as an unusual number, which can't be assessed.
    pub between_two_cinemas: bool,
    pub assessment: Option<IssueAssessment>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NearMiss {
    pub ffa_nr: u32,
    pub source: String,
    pub id: String,
    pub name: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub name_score: f64,
    pub street_score: f64,
    /// Its original rows in every table of its source.
    pub rows: Vec<SourceRows>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherTheater {
    pub theater_id: String,
    pub name: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub current_ffa: Option<u32>,
    /// The number the run or an accepted decision gives it, as `matchduck_fill_result` has it.
    pub gets_ffa: Option<u32>,
    pub status: FillStatus,
    /// `candidateNumber`: it has a candidate's number; `getsCandidateNumber`: the run or a decision gives it
    /// one; `same` or `sameAddress`: how it compares with the theater.
    pub relation: String,
}

/// The details of one theater of the customer's last run, whatever its status.
pub fn details(
    connection: &Connection,
    store: &FillStore,
    references: &ReferenceStore,
    customer: &str,
    theater_id: &str,
) -> Result<FillDetails> {
    let index = store.position(customer).ok_or_else(|| fill::no_customer(customer))?;
    let definition = &store.customers[index];
    let name = definition.name.as_str();
    if !has_run(connection, name)? {
        return Err(Error::Match(format!(
            "The fill for {name} hasn't run yet. Run it, then open the details of a theater."
        )));
    }
    let row = fill::row(connection, name, theater_id)?;
    let theater_id = row.theater_id.clone();
    let catalog = Catalog::read(connection)?;
    let theater = source_rows(connection, &catalog, &definition.source, &theater_id);
    let reference_exists = reference_tables_exist(connection)?;
    let mut candidates = Vec::new();
    for candidate in &row.candidates {
        let source_rows = candidate_rows(
            connection,
            &catalog,
            references,
            reference_exists,
            candidate.ffa_nr,
            &candidate.source,
            &candidate.id,
        )?;
        candidates.push(CandidateRows {
            ffa_nr: candidate.ffa_nr,
            source: candidate.source.clone(),
            id: candidate.id.clone(),
            source_rows,
        });
    }
    let mut seen = HashSet::new();
    let candidate_numbers: Vec<u32> = row
        .candidates
        .iter()
        .map(|candidate| candidate.ffa_nr)
        .filter(|number| seen.insert(*number))
        .collect();
    let numbers = candidate_numbers
        .iter()
        .map(|&number| number_details(connection, &catalog, references, reference_exists, number))
        .collect::<Result<Vec<_>>>()?;
    let mut near_misses = if reference_exists {
        near_misses(connection, &row, definition.source.main_table(), &candidate_numbers)?
    } else {
        Vec::new()
    };
    for miss in &mut near_misses {
        miss.rows = cinema_rows(connection, &catalog, references, &miss.source, &miss.id);
    }
    let other_theaters = other_theaters(connection, name, &row, &candidate_numbers)?;
    let facts = detail_facts::facts(&theater, &row, &numbers);
    let mut blocking: Vec<String> = Vec::new();
    for issue in numbers.iter().flat_map(|number| &number.issues) {
        if issue.between_two_cinemas && !blocking.contains(&issue.key) {
            blocking.push(issue.key.clone());
        }
    }
    Ok(FillDetails {
        customer: name.to_owned(),
        theater_id,
        theater,
        row,
        candidates,
        numbers,
        near_misses,
        other_theaters,
        facts,
        blocking,
    })
}

fn has_run(connection: &Connection, customer: &str) -> Result<bool> {
    if !fill::tables_exist(connection)? {
        return Ok(false);
    }
    let runs: i64 = connection.query_row(
        &format!("SELECT count(*) FROM {RUNS_TABLE} WHERE lower(customer) = lower(?)"),
        params![customer],
        |row| row.get(0),
    )?;
    Ok(runs > 0)
}

fn reference_tables_exist(connection: &Connection) -> Result<bool> {
    let count: i64 = connection.query_row(
        "SELECT count(*) FROM duckdb_tables() \
         WHERE database_name = current_database() AND schema_name = 'main' AND table_name IN (?, ?, ?, ?)",
        params![REFERENCE_TABLE, ISSUES_TABLE, NUMBERS_TABLE, SOURCES_TABLE],
        |row| row.get(0),
    )?;
    Ok(count == 4)
}

/// The rows of `source` with the ID; a table or column that is gone becomes the problem text.
pub(crate) fn source_rows(connection: &Connection, catalog: &Catalog, source: &TheaterSource, id: &str) -> SourceRows {
    let table = Some(source.main_table().to_owned());
    match read_rows(connection, catalog, source, id) {
        Ok((total, rows)) => SourceRows { table, total, rows, problem: None },
        Err(error) => SourceRows { table, total: 0, rows: Vec::new(), problem: Some(error.to_string()) },
    }
}

/// How many rows of the source have the ID, and the first of them with every column.
fn read_rows(
    connection: &Connection,
    catalog: &Catalog,
    source: &TheaterSource,
    id: &str,
) -> Result<(u64, Vec<Vec<RecordPart>>)> {
    let (parts, from, id_sql) = match source {
        TheaterSource::Flat { table, columns } => {
            let table = table_named(catalog, table)?;
            let id_sql = text(&format!("t.{}", column_named(table, &columns.id)?));
            (vec![("t", table)], format!("{} AS t", quote_identifier(&table.name)), id_sql)
        }
        TheaterSource::Vs { theater, address, city } => {
            let theater = table_named(catalog, theater)?;
            let address = table_named(catalog, address)?;
            let city = table_named(catalog, city)?;
            let from = format!(
                "{} AS t LEFT JOIN {} AS a ON a.{} = t.{} LEFT JOIN {} AS o ON o.{} = a.{}",
                quote_identifier(&theater.name),
                quote_identifier(&address.name),
                column_named(address, "AdresseID")?,
                column_named(theater, "AdresseID")?,
                quote_identifier(&city.name),
                column_named(city, "OrtID")?,
                column_named(address, "OrtID")?,
            );
            let id_sql = text(&format!("t.{}", column_named(theater, "TheaterID")?));
            (vec![("t", theater), ("a", address), ("o", city)], from, id_sql)
        }
    };
    let mut select = Vec::new();
    let mut shown: Vec<(&Table, Vec<&Column>)> = Vec::new();
    for (alias, table) in &parts {
        let columns: Vec<&Column> = table.columns.iter().filter(|column| !is_binary(&column.data_type)).collect();
        for column in &columns {
            select.push(format!("{alias}.{}", quote_identifier(&column.name)));
        }
        shown.push((*table, columns));
    }
    let total: i64 = connection.query_row(
        &format!("SELECT count(*) FROM {from} WHERE {id_sql} = ?"),
        params![id],
        |row| row.get(0),
    )?;
    if select.is_empty() {
        return Ok((reference::count(total), Vec::new()));
    }
    let mut statement = connection.prepare(&format!(
        "SELECT {} FROM {from} WHERE {id_sql} = ? ORDER BY t.rowid LIMIT {MAX_SOURCE_ROWS}",
        select.join(", ")
    ))?;
    let mut rows = statement.query(params![id])?;
    let mut records = Vec::new();
    while let Some(row) = rows.next()? {
        let mut index: usize = 0;
        let mut record = Vec::new();
        for (table, columns) in &shown {
            let mut fields = Vec::new();
            for column in columns {
                let value = row.get::<_, DuckValue>(index)?;
                index += 1;
                if let Some(value) = shown_value(value) {
                    fields.push(Field { column: column.name.clone(), value });
                }
            }
            record.push(RecordPart { table: table.name.clone(), fields });
        }
        records.push(record);
    }
    Ok((reference::count(total), records))
}

fn is_binary(data_type: &str) -> bool {
    let data_type = data_type.to_ascii_uppercase();
    data_type == "BLOB" || data_type == "BYTEA" || data_type == "VARBINARY" || data_type == "GEOMETRY"
}

/// The value as the UI gets query results; None for NULL, empty text, and binary values, also
/// binary that a dump import typed as text, such as VS `TheaterChangeUID`.
fn shown_value(value: DuckValue) -> Option<Value> {
    if matches!(value, DuckValue::Blob(_)) {
        return None;
    }
    match result_json::to_json(value) {
        Value::Null => None,
        Value::String(written) if written.trim().is_empty() || looks_binary(&written) => None,
        value => Some(value),
    }
}

/// Control characters other than tab and line breaks, or the replacement character of bytes that
/// weren't UTF-8: no person typed that.
fn looks_binary(text: &str) -> bool {
    text.chars()
        .any(|character| character == '\u{FFFD}' || (character.is_control() && !matches!(character, '\t' | '\n' | '\r')))
}

/// The candidate's rows in the source table its reference row came from.
fn candidate_rows(
    connection: &Connection,
    catalog: &Catalog,
    references: &ReferenceStore,
    reference_exists: bool,
    number: u32,
    source: &str,
    id: &str,
) -> Result<SourceRows> {
    let unknown = |problem: String, table: Option<String>| SourceRows {
        table,
        total: 0,
        rows: Vec::new(),
        problem: Some(problem),
    };
    let table = if reference_exists {
        let mut statement = connection.prepare(&format!(
            "SELECT source_table FROM {REFERENCE_TABLE} \
             WHERE lower(source) = lower(?) AND source_id = ? AND ffa_nr = ? ORDER BY rowid LIMIT 1"
        ))?;
        let mut found = statement.query_map(params![source, id, number as i64], |row| row.get::<_, String>(0))?;
        found.next().transpose()?
    } else {
        None
    };
    let Some(table) = table else {
        return Ok(unknown(
            format!("The reference no longer has {id} of {source} with {number}. Rebuild the reference and run the fill again."),
            None,
        ));
    };
    let Some(definition) = references.sources.iter().find(|known| known.name.eq_ignore_ascii_case(source)) else {
        return Ok(unknown(
            format!("There is no reference source {source} any more, so its row can't be shown."),
            Some(table),
        ));
    };
    let Some(theater_source) = definition.tables.iter().find(|known| known.main_table().eq_ignore_ascii_case(&table))
    else {
        return Ok(unknown(
            format!("The reference source {source} no longer reads {table}, so its row can't be shown."),
            Some(table),
        ));
    };
    if catalog.table(&table).is_none() {
        return Ok(unknown(
            format!("The table {table} of {source} doesn't exist any more. Import it again to see the row."),
            Some(table),
        ));
    }
    Ok(source_rows(connection, catalog, theater_source, id))
}

/// The cinema's rows in every table of its reference source that has the ID, such as SHARC's
/// cinema and hall sheets; none when the source is gone.
pub(crate) fn cinema_rows(
    connection: &Connection,
    catalog: &Catalog,
    references: &ReferenceStore,
    source: &str,
    id: &str,
) -> Vec<SourceRows> {
    let Some(definition) = references.sources.iter().find(|known| known.name.eq_ignore_ascii_case(source)) else {
        return Vec::new();
    };
    definition
        .tables
        .iter()
        .map(|table| source_rows(connection, catalog, table, id))
        .filter(|rows| rows.total > 0 || rows.problem.is_some())
        .collect()
}

/// The number's status, every reference row with it and that row's original rows, and the
/// differences that involve it.
pub(crate) fn number_details(
    connection: &Connection,
    catalog: &Catalog,
    references: &ReferenceStore,
    reference_exists: bool,
    number: u32,
) -> Result<NumberDetails> {
    let mut details = NumberDetails { ffa_nr: number, status: None, holders: Vec::new(), issues: Vec::new() };
    if !reference_exists {
        return Ok(details);
    }
    let wanted = number as i64;
    let mut statement = connection.prepare(&format!("SELECT status FROM {NUMBERS_TABLE} WHERE ffa_nr = ?"))?;
    details.status = statement
        .query_map(params![wanted], |row| row.get::<_, String>(0))?
        .next()
        .transpose()?;
    let mut statement = connection.prepare(&format!(
        "SELECT r.source, r.source_id, r.name, r.street, r.postal_code, r.city \
         FROM {REFERENCE_TABLE} AS r LEFT JOIN {SOURCES_TABLE} AS s ON lower(s.source) = lower(r.source) \
         WHERE r.ffa_nr = ? ORDER BY s.position NULLS LAST, r.rowid"
    ))?;
    let holders = statement
        .query_map(params![wanted], |row| {
            let text = |index: usize| -> duckdb::Result<String> {
                Ok(row.get::<_, Option<String>>(index)?.unwrap_or_default())
            };
            Ok(IssueSide {
                source: text(0)?,
                id: text(1)?,
                name: text(2)?,
                street: text(3)?,
                postal_code: text(4)?,
                city: text(5)?,
                ffa: number.to_string(),
            })
        })?
        .collect::<duckdb::Result<Vec<_>>>()?;
    details.holders = holders
        .into_iter()
        .map(|cinema| {
            let rows = cinema_rows(connection, catalog, references, &cinema.source, &cinema.id);
            ReferenceCinema { cinema, rows }
        })
        .collect();
    details.issues = reference::open_issues_with_number(connection, references, number)?
        .into_iter()
        .map(|issue| NumberIssue {
            between_two_cinemas: issue.b.is_some(),
            key: issue.key,
            kind: issue.kind,
            detail: issue.detail,
            assessment: issue.assessment,
        })
        .collect();
    Ok(details)
}

/// Reference rows that share a block with the theater and compare `Different`, but whose name
/// or street comes close: what the matcher just missed.
fn near_misses(
    connection: &Connection,
    theater: &FillRow,
    own_table: &str,
    candidate_numbers: &[u32],
) -> Result<Vec<NearMiss>> {
    let key = place_key(&theater.name, &theater.street, &theater.postal_code, &theater.city);
    let blocks: HashSet<String> = key.blocks().into_iter().collect();
    if blocks.is_empty() {
        return Ok(Vec::new());
    }
    let mut statement = connection.prepare(&format!(
        "SELECT source, source_id, ffa_nr, name, street, postal_code, city FROM {REFERENCE_TABLE} \
         WHERE lower(source_table) <> lower(?) ORDER BY rowid"
    ))?;
    let rows = statement
        .query_map(params![own_table], |row| {
            let text = |index: usize| -> duckdb::Result<String> {
                Ok(row.get::<_, Option<String>>(index)?.unwrap_or_default())
            };
            Ok(NearMiss {
                ffa_nr: u32::try_from(row.get::<_, i64>(2)?).unwrap_or_default(),
                source: text(0)?,
                id: text(1)?,
                name: text(3)?,
                street: text(4)?,
                postal_code: text(5)?,
                city: text(6)?,
                name_score: 0.0,
                street_score: 0.0,
                rows: Vec::new(),
            })
        })?
        .collect::<duckdb::Result<Vec<_>>>()?;
    let mut misses = Vec::new();
    for mut found in rows {
        if candidate_numbers.contains(&found.ffa_nr) {
            continue;
        }
        let other = place_key(&found.name, &found.street, &found.postal_code, &found.city);
        if !other.blocks().iter().any(|block| blocks.contains(block)) {
            continue;
        }
        let comparison = compare(&key, &other);
        if comparison.verdict != Verdict::Different
            || (comparison.name < NEAR_MISS_MIN && comparison.street < NEAR_MISS_MIN)
        {
            continue;
        }
        found.name_score = rounded(comparison.name);
        found.street_score = rounded(comparison.street);
        misses.push(found);
    }
    misses.sort_by(|a, b| (b.name_score + b.street_score).total_cmp(&(a.name_score + a.street_score)));
    misses.truncate(MAX_NEAR_MISSES);
    Ok(misses)
}

/// The customer's theaters that hold a candidate's number or get one in this run, then those at
/// the same postal code or in the same town that compare `Same` or `SameAddress` with the theater.
fn other_theaters(
    connection: &Connection,
    customer: &str,
    theater: &FillRow,
    candidate_numbers: &[u32],
) -> Result<Vec<OtherTheater>> {
    let mut conditions = Vec::new();
    if !candidate_numbers.is_empty() {
        let numbers: Vec<String> = candidate_numbers.iter().map(u32::to_string).collect();
        conditions.push(format!("f.current_ffa IN ({})", numbers.join(", ")));
        conditions.push(format!("r.ffa_nr IN ({})", numbers.join(", ")));
    }
    if !theater.postal_code.is_empty() {
        conditions.push(format!("f.postal_code = {}", quote_literal(&theater.postal_code)));
    }
    if !theater.city.is_empty() {
        conditions.push(format!("lower(f.city) = lower({})", quote_literal(&theater.city)));
    }
    if conditions.is_empty() {
        return Ok(Vec::new());
    }
    let mut statement = connection.prepare(&format!(
        "SELECT f.theater_id, f.name, f.street, f.postal_code, f.city, f.current_ffa, f.status, r.ffa_nr \
         FROM {FILL_TABLE} AS f \
         LEFT JOIN {RESULT_VIEW} AS r ON lower(r.customer) = lower(f.customer) AND r.theater_id = f.theater_id \
         WHERE lower(f.customer) = lower(?) AND f.theater_id <> ? AND ({}) \
         ORDER BY TRY_CAST(f.theater_id AS BIGINT) NULLS LAST, f.theater_id",
        conditions.join(" OR ")
    ))?;
    let rows = statement
        .query_map(params![customer, theater.theater_id], |row| {
            let text = |index: usize| -> duckdb::Result<String> {
                Ok(row.get::<_, Option<String>>(index)?.unwrap_or_default())
            };
            Ok(OtherTheater {
                theater_id: text(0)?,
                name: text(1)?,
                street: text(2)?,
                postal_code: text(3)?,
                city: text(4)?,
                current_ffa: row.get::<_, Option<i64>>(5)?.and_then(|number| u32::try_from(number).ok()),
                gets_ffa: row.get::<_, Option<i64>>(7)?.and_then(|number| u32::try_from(number).ok()),
                status: FillStatus::parse(&text(6)?),
                relation: String::new(),
            })
        })?
        .collect::<duckdb::Result<Vec<_>>>()?;
    let key = place_key(&theater.name, &theater.street, &theater.postal_code, &theater.city);
    let mut related = Vec::new();
    let mut at_place = Vec::new();
    for mut other in rows {
        if other.current_ffa.is_some_and(|number| candidate_numbers.contains(&number)) {
            other.relation = "candidateNumber".to_owned();
            related.push(other);
            continue;
        }
        if other.gets_ffa.is_some_and(|number| candidate_numbers.contains(&number)) {
            other.relation = "getsCandidateNumber".to_owned();
            related.push(other);
            continue;
        }
        let comparison = compare(&key, &place_key(&other.name, &other.street, &other.postal_code, &other.city));
        let relation = match comparison.verdict {
            Verdict::Same => "same",
            Verdict::SameAddress => "sameAddress",
            _ => continue,
        };
        other.relation = relation.to_owned();
        at_place.push(other);
    }
    related.extend(at_place);
    related.truncate(MAX_OTHER_THEATERS);
    Ok(related)
}

fn place_key(name: &str, street: &str, postal_code: &str, city: &str) -> PlaceKey {
    PlaceKey::new(&Place { name, street, postal_code, city })
}

fn rounded(score: f64) -> f64 {
    (score * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reference::ReferenceSource;
    use crate::theater_source::FlatColumns;

    /// Made up: a VS customer, a flat source with one row per hall, and a VS source.
    const TABLES: &str = "CREATE TABLE kd_Theater (TheaterID INTEGER, Theater VARCHAR, AdresseID INTEGER, FFANr INTEGER, \
            Betreiber VARCHAR, Notiz VARCHAR, Bild BLOB); \
         INSERT INTO kd_Theater VALUES \
             (1, 'Lichtwerk', 1, 0, 'Filmfreunde e.V.', '', CAST('bild' AS BLOB)), \
             (2, 'Kulturhalle', 1, 0, NULL, NULL, NULL), \
             (3, 'Sonnenblick', 2, 7301, NULL, 'Saal 2 geschlossen', NULL), \
             (4, 'Fernblick', 3, 0, NULL, NULL, NULL); \
         CREATE TABLE kd_Adresse (AdresseID INTEGER, Strasse VARCHAR, PLZ VARCHAR, OrtID INTEGER); \
         INSERT INTO kd_Adresse VALUES (1, 'Uferweg 3', '12345', 1), (2, 'Bergstr. 9', '12345', 1), \
             (3, 'Talweg 1', '54321', 2); \
         CREATE TABLE kd_Ort (OrtID INTEGER, Ort VARCHAR); \
         INSERT INTO kd_Ort VALUES (1, 'Musterstadt'), (2, 'Andersdorf'); \
         CREATE TABLE ra_saal (\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, Strasse VARCHAR, Stadt VARCHAR, \
             \"FFA ID\" VARCHAR, \"Saal Name\" VARCHAR); \
         INSERT INTO ra_saal VALUES \
             (1, 'Lichtwerk', 'Uferweg 3', 'Musterstadt', '7301', 'Saal 1'), \
             (1, 'Lichtwerk', 'Uferweg 3', 'Musterstadt', '7301', 'Saal 2'), \
             (2, 'Sonnenblick', 'Bergstr. 9', 'Musterstadt', '7302', 'Saal 1'), \
             (3, 'Hafenbar', 'Uferweg 30', 'Musterstadt', '7303', 'Saal 1'); \
         CREATE TABLE rb_Theater (TheaterID INTEGER, Theater VARCHAR, AdresseID INTEGER, FFANr INTEGER, \
             Betreiberwechsel DATE); \
         INSERT INTO rb_Theater VALUES (50, 'Lichtwerk Kino', 1, 7305, DATE '2024-07-01'), \
             (51, 'Altes Kino', 2, 7301, NULL); \
         CREATE TABLE rb_Adresse (AdresseID INTEGER, Strasse VARCHAR, PLZ VARCHAR, OrtID INTEGER); \
         INSERT INTO rb_Adresse VALUES (1, 'Uferweg 3', '12345', 1), (2, 'Hafenstr. 1', '99999', 2); \
         CREATE TABLE rb_Ort (OrtID INTEGER, Ort VARCHAR); \
         INSERT INTO rb_Ort VALUES (1, 'Musterstadt'), (2, 'Fernheim');";

    fn customer_source() -> TheaterSource {
        TheaterSource::Vs { theater: "kd_Theater".into(), address: "kd_Adresse".into(), city: "kd_Ort".into() }
    }

    fn setup() -> (Connection, FillStore, ReferenceStore) {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(TABLES).unwrap();
        let mut references = ReferenceStore::default();
        references
            .set(ReferenceSource {
                name: "SAAL".into(),
                tables: vec![TheaterSource::Flat {
                    table: "ra_saal".into(),
                    columns: FlatColumns {
                        id: "Kino ID".into(),
                        name: "Kino Name".into(),
                        ffa: "FFA ID".into(),
                        street: Some("Strasse".into()),
                        postal_code: None,
                        city: Some("Stadt".into()),
                    },
                }],
            })
            .unwrap();
        references
            .set(ReferenceSource {
                name: "STAMM".into(),
                tables: vec![TheaterSource::Vs {
                    theater: "rb_Theater".into(),
                    address: "rb_Adresse".into(),
                    city: "rb_Ort".into(),
                }],
            })
            .unwrap();
        reference::load(&connection, &references, None).unwrap();
        let mut store = FillStore::default();
        store.set("KD", customer_source()).unwrap();
        fill::run(&connection, &store.customers[0]).unwrap();
        (connection, store, references)
    }

    fn fields(part: &RecordPart) -> Vec<String> {
        part.fields
            .iter()
            .map(|field| match &field.value {
                Value::String(written) => format!("{}={written}", field.column),
                other => format!("{}={other}", field.column),
            })
            .collect()
    }

    fn candidate<'a>(details: &'a FillDetails, number: u32) -> &'a CandidateRows {
        details.candidates.iter().find(|candidate| candidate.ffa_nr == number).unwrap()
    }

    #[test]
    fn the_theater_and_its_candidates_come_with_every_column_of_their_rows() {
        let (connection, store, references) = setup();

        let details = details(&connection, &store, &references, "kd", "1").unwrap();

        assert_eq!((details.customer.as_str(), details.theater_id.as_str()), ("KD", "1"));
        let theater = &details.theater;
        assert_eq!((theater.table.as_deref(), theater.total, theater.problem.as_deref()), (Some("kd_Theater"), 1, None));
        let parts = &theater.rows[0];
        assert_eq!(
            parts.iter().map(|part| part.table.as_str()).collect::<Vec<_>>(),
            ["kd_Theater", "kd_Adresse", "kd_Ort"]
        );
        assert_eq!(fields(&parts[0]), ["TheaterID=1", "Theater=Lichtwerk", "AdresseID=1", "FFANr=0", "Betreiber=Filmfreunde e.V."]);
        assert_eq!(fields(&parts[1]), ["AdresseID=1", "Strasse=Uferweg 3", "PLZ=12345", "OrtID=1"]);
        assert_eq!(fields(&parts[2]), ["OrtID=1", "Ort=Musterstadt"]);

        let numbers: Vec<u32> = details.row.candidates.iter().map(|candidate| candidate.ffa_nr).collect();
        assert_eq!(details.candidates.iter().map(|candidate| candidate.ffa_nr).collect::<Vec<_>>(), numbers);
        assert!(numbers.contains(&7301) && numbers.contains(&7305), "{numbers:?}");

        let halls = &candidate(&details, 7301).source_rows;
        assert_eq!((halls.table.as_deref(), halls.total, halls.rows.len()), (Some("ra_saal"), 2, 2));
        assert_eq!(
            fields(&halls.rows[0][0]),
            ["Kino ID=1", "Kino Name=Lichtwerk", "Strasse=Uferweg 3", "Stadt=Musterstadt", "FFA ID=7301", "Saal Name=Saal 1"]
        );
        assert_eq!(fields(&halls.rows[1][0]).last().map(String::as_str), Some("Saal Name=Saal 2"));

        let vs = &candidate(&details, 7305);
        assert_eq!((vs.source.as_str(), vs.id.as_str()), ("STAMM", "50"));
        let parts = &vs.source_rows.rows[0];
        assert_eq!(
            fields(&parts[0]),
            ["TheaterID=50", "Theater=Lichtwerk Kino", "AdresseID=1", "FFANr=7305", "Betreiberwechsel=2024-07-01"]
        );
        assert_eq!(fields(&parts[1]), ["AdresseID=1", "Strasse=Uferweg 3", "PLZ=12345", "OrtID=1"]);
        assert_eq!(fields(&parts[2]), ["OrtID=1", "Ort=Musterstadt"]);
    }

    #[test]
    fn who_else_has_a_disputed_number_and_the_difference_that_disputes_it() {
        let (connection, store, references) = setup();

        let details = details(&connection, &store, &references, "KD", "1").unwrap();

        let number = details.numbers.iter().find(|number| number.ffa_nr == 7301).unwrap();
        assert_eq!(number.status.as_deref(), Some("disputed"));
        let holders: Vec<String> = number
            .holders
            .iter()
            .map(|holder| format!("{}:{} {}", holder.cinema.source, holder.cinema.id, holder.cinema.name))
            .collect();
        assert_eq!(holders, ["SAAL:1 Lichtwerk", "STAMM:51 Altes Kino"]);
        assert!(
            number.issues.iter().any(|issue| issue.kind == IssueKind::NumberDisputed
                && issue.detail
                    == "SAAL has 7301 for Lichtwerk, Uferweg 3, Musterstadt; STAMM has it for Altes Kino, Hafenstr. 1, \
                        99999 Fernheim."),
            "{:?}",
            number.issues.iter().map(|issue| issue.detail.as_str()).collect::<Vec<_>>()
        );
        assert_eq!(details.numbers.len(), details.row.candidates.len());

        let miss = details.near_misses.iter().find(|miss| miss.ffa_nr == 7303).unwrap();
        assert_eq!((miss.source.as_str(), miss.id.as_str(), miss.street_score), ("SAAL", "3", 0.5));
        assert!(details.near_misses.iter().all(|miss| miss.ffa_nr != 7301 && miss.ffa_nr != 7305));
    }

    #[test]
    fn every_holder_and_near_miss_comes_with_its_rows_in_every_table_of_its_source() {
        let (connection, store, mut references) = setup();
        connection
            .execute_batch(
                "CREATE TABLE ra_extra (\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, \"FFA ID\" VARCHAR, Notiz VARCHAR); \
                 INSERT INTO ra_extra VALUES (1, 'Lichtwerk', '7301', 'Saal 3 im Anbau');",
            )
            .unwrap();
        references.sources[0].tables.push(TheaterSource::Flat {
            table: "ra_extra".into(),
            columns: FlatColumns {
                id: "Kino ID".into(),
                name: "Kino Name".into(),
                ffa: "FFA ID".into(),
                street: None,
                postal_code: None,
                city: None,
            },
        });

        let details = details(&connection, &store, &references, "KD", "1").unwrap();

        let number = details.numbers.iter().find(|number| number.ffa_nr == 7301).unwrap();
        let tables = |holder: &ReferenceCinema| -> Vec<(Option<String>, u64)> {
            holder.rows.iter().map(|rows| (rows.table.clone(), rows.total)).collect()
        };
        assert_eq!(tables(&number.holders[0]), [(Some("ra_saal".to_owned()), 2), (Some("ra_extra".to_owned()), 1)]);
        assert_eq!(tables(&number.holders[1]), [(Some("rb_Theater".to_owned()), 1)]);
        let address = &number.holders[1].rows[0].rows[0][1];
        assert_eq!(fields(address), ["AdresseID=2", "Strasse=Hafenstr. 1", "PLZ=99999", "OrtID=2"]);
        let miss = details.near_misses.iter().find(|miss| miss.ffa_nr == 7303).unwrap();
        assert_eq!(miss.rows.iter().map(|rows| rows.total).collect::<Vec<_>>(), [1]);
    }

    #[test]
    fn the_customers_other_theaters_with_a_candidates_number_or_at_the_same_address() {
        let (connection, store, references) = setup();

        let details = details(&connection, &store, &references, "KD", "1").unwrap();

        let others: Vec<String> = details
            .other_theaters
            .iter()
            .map(|other| {
                format!(
                    "{} {} {} {}",
                    other.theater_id,
                    other.relation,
                    other.current_ffa.map_or("-".to_owned(), |number| number.to_string()),
                    other.status.as_str()
                )
            })
            .collect();
        assert_eq!(others, ["3 candidateNumber 7301 differs", "2 sameAddress - review"]);
    }

    #[test]
    fn a_theater_that_gets_a_candidates_number_by_a_decision_is_another_theater_too() {
        let (connection, mut store, references) = setup();
        let definition = fill::decide(&connection, &mut store, "KD", "2", fill::DecisionChange::Accept { ffa_nr: 7305 }).unwrap();
        fill::mirror_decisions(&connection, &definition).unwrap();

        let details = details(&connection, &store, &references, "KD", "1").unwrap();

        let gets: Vec<(&str, &str, Option<u32>)> = details
            .other_theaters
            .iter()
            .map(|other| (other.theater_id.as_str(), other.relation.as_str(), other.gets_ffa))
            .collect();
        assert_eq!(gets, [("2", "getsCandidateNumber", Some(7305)), ("3", "candidateNumber", None)]);
    }

    #[test]
    fn each_difference_carries_the_key_the_reference_tools_take_and_blocking_lists_the_open_ones_once() {
        let (connection, store, mut references) = setup();

        let details = details(&connection, &store, &references, "KD", "1").unwrap();

        let number = details.numbers.iter().find(|number| number.ffa_nr == 7301).unwrap();
        let disputed = number.issues.iter().find(|issue| issue.kind == IssueKind::NumberDisputed).unwrap();
        assert_eq!(reference::issue(&connection, &references, &disputed.key).unwrap().key, disputed.key);
        assert!(disputed.between_two_cinemas && disputed.assessment.is_none());
        let same_cinema = number.issues.iter().find(|issue| issue.kind == IssueKind::CinemaDisputed).unwrap();
        assert_eq!(details.blocking, [disputed.key.clone(), same_cinema.key.clone()]);

        for key in &details.blocking {
            reference::assess(
                &connection,
                &mut references,
                key,
                Some(reference::IssueAssessmentChange { verdict: reference::IssueVerdict::BothRight, note: None }),
            )
            .unwrap();
        }
        reference::reassess(&connection, &references).unwrap();
        let settled = super::details(&connection, &store, &references, "KD", "1").unwrap();
        assert!(settled.blocking.is_empty(), "{:?}", settled.blocking);
    }

    #[test]
    fn text_that_is_binary_is_left_out_and_text_with_umlauts_is_kept() {
        assert_eq!(shown_value(DuckValue::Text("\u{0}\u{0}\u{0}O\u{FFFD}\u{e}".into())), None);
        assert_eq!(shown_value(DuckValue::Text("abc\u{0}".into())), None);
        assert_eq!(shown_value(DuckValue::Text("Kölner Straße\tSaal 2\n".into())), Some(Value::String("Kölner Straße\tSaal 2\n".into())));
    }

    #[test]
    fn a_candidate_whose_source_table_was_deleted_names_the_problem() {
        let (connection, store, references) = setup();
        connection.execute_batch("DROP TABLE ra_saal").unwrap();

        let details = details(&connection, &store, &references, "KD", "1").unwrap();

        let halls = &candidate(&details, 7301).source_rows;
        assert_eq!(
            halls.problem.as_deref(),
            Some("The table ra_saal of SAAL doesn't exist any more. Import it again to see the row.")
        );
        assert!(halls.rows.is_empty());
        assert!(candidate(&details, 7305).source_rows.problem.is_none());
        let mut without_source = ReferenceStore::default();
        without_source.sources.push(references.sources[1].clone());
        let details = super::details(&connection, &store, &without_source, "KD", "1").unwrap();
        assert_eq!(
            candidate(&details, 7301).source_rows.problem.as_deref(),
            Some("There is no reference source SAAL any more, so its row can't be shown.")
        );
    }

    #[test]
    fn an_unknown_customer_a_customer_without_a_run_and_an_unknown_theater_are_refused() {
        let (connection, mut store, references) = setup();
        store.set("Neu", customer_source()).unwrap();

        let errors = [("Nobody", "1"), ("neu", "1"), ("KD", "99")]
            .map(|(customer, theater_id)| details(&connection, &store, &references, customer, theater_id).err().unwrap().to_string());

        assert_eq!(
            errors,
            [
                "There is no fill for Nobody. Run the fill for it first.",
                "The fill for Neu hasn't run yet. Run it, then open the details of a theater.",
                "Theater 99 isn't in the last fill run for KD. Run the fill again.",
            ]
        );
    }
}

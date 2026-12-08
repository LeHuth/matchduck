//! The FFA reference: every FFA number we know, from any number of sources (SHARC, TOBIS,
//! later other customers), with the cinema it belongs to, and the places where the sources
//! disagree. Source definitions live in `reference.json`; the rows, issues, and number
//! statuses are rebuilt from the source tables into `matchduck_reference…` tables, and the
//! view `ffa_reference` shows one row per number. Rows stay when a source table is deleted.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use address_match::{Place, PlaceKey, Verdict, compare};
use duckdb::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::database::in_transaction;
use crate::error::{Error, Result};
use crate::matching::quote_literal;
use crate::theater_source::{FfaValue, TheaterSource, ffa_number};

pub(crate) const REFERENCE_TABLE: &str = "matchduck_reference";
pub(crate) const ISSUES_TABLE: &str = "matchduck_reference_issues";
pub(crate) const NUMBERS_TABLE: &str = "matchduck_reference_numbers";
pub(crate) const SOURCES_TABLE: &str = "matchduck_reference_sources";
const REFERENCE_VIEW: &str = "ffa_reference";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceSource {
    pub name: String,
    pub tables: Vec<TheaterSource>,
}

/// The content of `reference.json`, sources in the order the user added them.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReferenceStore {
    pub sources: Vec<ReferenceSource>,
}

impl ReferenceStore {
    /// Replaces the source of the same name, ignoring case, in its place; a new one goes last.
    pub fn set(&mut self, mut source: ReferenceSource) -> Result<()> {
        source.name = source.name.trim().to_owned();
        if source.name.is_empty() {
            return Err(Error::Match(
                "Give the reference source a name, such as SHARC.".to_owned(),
            ));
        }
        if source.tables.is_empty() {
            return Err(Error::Match(format!(
                "Choose at least one table for the reference source {}.",
                source.name
            )));
        }
        match self.position(&source.name) {
            Some(index) => self.sources[index] = source,
            None => self.sources.push(source),
        }
        Ok(())
    }

    pub fn remove(&mut self, name: &str) {
        self.sources
            .retain(|source| !source.name.eq_ignore_ascii_case(name.trim()));
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.sources
            .iter()
            .position(|source| source.name.eq_ignore_ascii_case(name.trim()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceOverview {
    pub sources: Vec<SourceSummary>,
    pub numbers: NumberCounts,
    pub issues: Vec<ReferenceIssue>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSummary {
    pub name: String,
    pub tables: Vec<TheaterSource>,
    /// Distinct cinemas in the source tables, with a number or without.
    pub cinemas: u64,
    pub with_number: u64,
    pub distinct_numbers: u64,
    /// When the rows were read, UTC; None before the first load.
    pub loaded_at: Option<String>,
    pub missing_tables: Vec<String>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NumberCounts {
    pub total: u64,
    pub confirmed: u64,
    pub single: u64,
    pub disputed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum IssueKind {
    InvalidNumber,
    UnusualNumber,
    NumberReused,
    NumberDisputed,
    CinemaDisputed,
}

const ISSUE_KINDS: [(IssueKind, &str); 5] = [
    (IssueKind::InvalidNumber, "invalid_number"),
    (IssueKind::UnusualNumber, "unusual_number"),
    (IssueKind::NumberReused, "number_reused"),
    (IssueKind::NumberDisputed, "number_disputed"),
    (IssueKind::CinemaDisputed, "cinema_disputed"),
];

impl IssueKind {
    /// The name in `matchduck_reference_issues.kind`.
    pub fn as_str(self) -> &'static str {
        ISSUE_KINDS
            .iter()
            .find(|(kind, _)| *kind == self)
            .map(|(_, name)| *name)
            .unwrap_or_default()
    }

    pub(crate) fn parse(name: &str) -> Option<IssueKind> {
        ISSUE_KINDS
            .iter()
            .find(|(_, known)| *known == name)
            .map(|(kind, _)| *kind)
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceIssue {
    pub kind: IssueKind,
    /// None for an invalid number, and for `cinemaDisputed`, whose sides have different numbers.
    pub ffa_nr: Option<u32>,
    pub detail: String,
    pub a: IssueSide,
    pub b: Option<IssueSide>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueSide {
    pub source: String,
    pub id: String,
    pub name: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub ffa: String,
}

/// One row of a source table, as [`TheaterSource::select_sql`] gives it.
struct SourceRow {
    table: String,
    id: Option<String>,
    name: Option<String>,
    street: Option<String>,
    postal_code: Option<String>,
    city: Option<String>,
    ffa: Option<String>,
}

impl SourceRow {
    fn side(&self, source: &str) -> IssueSide {
        IssueSide {
            source: source.to_owned(),
            id: self.id.clone().unwrap_or_default(),
            name: self.name.clone().unwrap_or_default(),
            street: self.street.clone().unwrap_or_default(),
            postal_code: self.postal_code.clone().unwrap_or_default(),
            city: self.city.clone().unwrap_or_default(),
            ffa: self.ffa.clone().unwrap_or_default(),
        }
    }
}

/// What one source's tables give: the rows with a number, once per cinema and number.
struct SourceLoad {
    name: String,
    numbered: Vec<(SourceRow, u32)>,
    invalid: Vec<SourceRow>,
    cinemas: u64,
    with_number: u64,
    distinct_numbers: u64,
}

/// One row of `matchduck_reference`, with its normalized place.
struct Entry {
    side: IssueSide,
    number: u32,
    key: PlaceKey,
}

/// Reloads `only`, or with None every source whose tables exist, then recomputes the
/// issues and statuses, in one transaction.
pub fn load(connection: &Connection, store: &ReferenceStore, only: Option<&str>) -> Result<()> {
    let catalog = Catalog::read(connection)?;
    let selected: Vec<&ReferenceSource> = match only {
        Some(name) => {
            let index = store.position(name).ok_or_else(|| {
                Error::Match(format!("There is no reference source {name}."))
            })?;
            vec![&store.sources[index]]
        }
        None => store
            .sources
            .iter()
            .filter(|source| {
                source
                    .tables
                    .iter()
                    .all(|table| table.missing_tables(&catalog).is_empty())
            })
            .collect(),
    };
    let loads = selected
        .into_iter()
        .map(|source| read_source(connection, &catalog, source))
        .collect::<Result<Vec<_>>>()?;
    in_transaction(connection, || {
        ensure_tables(connection)?;
        for load in &loads {
            replace_rows(connection, load)?;
        }
        refresh(connection, store)
    })
}

/// Removes the rows and issues of sources that `store` no longer has.
pub fn remove_missing(connection: &Connection, store: &ReferenceStore) -> Result<()> {
    if !tables_exist(connection)? {
        return Ok(());
    }
    in_transaction(connection, || refresh(connection, store))
}

/// Empty lists before the first source; reading creates nothing.
pub fn overview(connection: &Connection, store: &ReferenceStore) -> Result<ReferenceOverview> {
    let catalog = Catalog::read(connection)?;
    let exists = tables_exist(connection)?;
    let mut loaded: HashMap<String, (u64, u64, u64, String)> = HashMap::new();
    let mut numbers = NumberCounts::default();
    let mut issues = Vec::new();
    if exists {
        let mut statement = connection.prepare(&format!(
            "SELECT lower(source), cinemas, with_number, distinct_numbers, strftime(loaded_at, '%Y-%m-%d %H:%M') \
             FROM {SOURCES_TABLE}"
        ))?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                (
                    count(row.get(1)?),
                    count(row.get(2)?),
                    count(row.get(3)?),
                    row.get::<_, String>(4)?,
                ),
            ))
        })?;
        for row in rows {
            let (name, counts) = row?;
            loaded.insert(name, counts);
        }
        let mut statement =
            connection.prepare(&format!("SELECT status, count(*) FROM {NUMBERS_TABLE} GROUP BY status"))?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, count(row.get(1)?)))
        })?;
        for row in rows {
            let (status, how_many) = row?;
            numbers.total += how_many;
            match status.as_str() {
                "confirmed" => numbers.confirmed += how_many,
                "single" => numbers.single += how_many,
                _ => numbers.disputed += how_many,
            }
        }
        issues = read_issues(connection)?;
    }
    let sources = store
        .sources
        .iter()
        .map(|source| {
            let (cinemas, with_number, distinct_numbers, loaded_at) =
                match loaded.get(&source.name.to_lowercase()) {
                    Some((cinemas, with_number, distinct, at)) => {
                        (*cinemas, *with_number, *distinct, Some(at.clone()))
                    }
                    None => (0, 0, 0, None),
                };
            let mut missing_tables: Vec<String> = Vec::new();
            for table in source.tables.iter().flat_map(|table| table.missing_tables(&catalog)) {
                if !missing_tables.contains(&table) {
                    missing_tables.push(table);
                }
            }
            SourceSummary {
                name: source.name.clone(),
                tables: source.tables.clone(),
                cinemas,
                with_number,
                distinct_numbers,
                loaded_at,
                missing_tables,
            }
        })
        .collect();
    Ok(ReferenceOverview {
        sources,
        numbers,
        issues,
    })
}

pub(crate) fn count(value: i64) -> u64 {
    value.max(0) as u64
}

/// Reads every table of the source. A cinema (same `id`) with the same number in several
/// rows or tables, such as one row per hall, counts once; rows without an `id` count each.
fn read_source(
    connection: &Connection,
    catalog: &Catalog,
    source: &ReferenceSource,
) -> Result<SourceLoad> {
    let mut load = SourceLoad {
        name: source.name.clone(),
        numbered: Vec::new(),
        invalid: Vec::new(),
        cinemas: 0,
        with_number: 0,
        distinct_numbers: 0,
    };
    let mut cinemas = HashSet::new();
    let mut numbered_cinemas = HashSet::new();
    let mut numbers = HashSet::new();
    let mut seen_numbers = HashSet::new();
    let mut seen_invalid = HashSet::new();
    let mut unnamed = 0_u64;
    for table in &source.tables {
        let sql = table.select_sql(catalog)?;
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map([], |row| {
            Ok(SourceRow {
                table: table.main_table().to_owned(),
                id: row.get(0)?,
                name: row.get(1)?,
                street: row.get(2)?,
                postal_code: row.get(3)?,
                city: row.get(4)?,
                ffa: row.get(5)?,
            })
        })?;
        for row in rows {
            let row = row?;
            let cinema = match &row.id {
                Some(id) => id.clone(),
                None => {
                    unnamed += 1;
                    format!("\0{unnamed}")
                }
            };
            cinemas.insert(cinema.clone());
            let raw = row.ffa.clone().unwrap_or_default();
            match ffa_number(&raw) {
                FfaValue::None => {}
                FfaValue::Invalid => {
                    if seen_invalid.insert((cinema, raw)) {
                        load.invalid.push(row);
                    }
                }
                FfaValue::Number(number) => {
                    numbered_cinemas.insert(cinema.clone());
                    numbers.insert(number);
                    if seen_numbers.insert((cinema, number)) {
                        load.numbered.push((row, number));
                    }
                }
            }
        }
    }
    load.cinemas = cinemas.len() as u64;
    load.with_number = numbered_cinemas.len() as u64;
    load.distinct_numbers = numbers.len() as u64;
    Ok(load)
}

fn replace_rows(connection: &Connection, load: &SourceLoad) -> Result<()> {
    delete_source(connection, &load.name)?;
    insert_rows(
        connection,
        &format!("{REFERENCE_TABLE} (source, source_table, source_id, ffa_nr, name, street, postal_code, city, loaded_at)"),
        load.numbered.iter().map(|(row, number)| {
            vec![
                literal(Some(&load.name)),
                literal(Some(&row.table)),
                literal(row.id.as_deref()),
                number.to_string(),
                literal(row.name.as_deref()),
                literal(row.street.as_deref()),
                literal(row.postal_code.as_deref()),
                literal(row.city.as_deref()),
                "CAST(now() AS TIMESTAMP)".to_owned(),
            ]
        }),
    )?;
    let invalid = load.invalid.iter().map(|row| {
        let side = row.side(&load.name);
        let detail = format!(
            "{} has \"{}\" as the FFA number of {}, which isn't a number. The row is left out of the \
             reference; correct the number in {}.",
            load.name,
            side.ffa,
            describe(&side),
            load.name
        );
        issue_values(IssueKind::InvalidNumber, None, &side, None, &detail)
    });
    insert_rows(connection, ISSUES_TABLE, invalid)?;
    connection.execute(
        &format!(
            "INSERT INTO {SOURCES_TABLE} (source, position, cinemas, with_number, distinct_numbers, loaded_at) \
             VALUES (?, 0, ?, ?, ?, CAST(now() AS TIMESTAMP))"
        ),
        params![
            load.name,
            load.cinemas as i64,
            load.with_number as i64,
            load.distinct_numbers as i64
        ],
    )?;
    Ok(())
}

fn delete_source(connection: &Connection, name: &str) -> Result<()> {
    for sql in [
        format!("DELETE FROM {REFERENCE_TABLE} WHERE lower(source) = lower(?)"),
        format!("DELETE FROM {ISSUES_TABLE} WHERE kind = 'invalid_number' AND lower(source_a) = lower(?)"),
        format!("DELETE FROM {SOURCES_TABLE} WHERE lower(source) = lower(?)"),
    ] {
        connection.execute(&sql, params![name])?;
    }
    Ok(())
}

/// Drops the rows of sources the store no longer has, puts the sources in the store's
/// order, and recomputes the issues between rows and the statuses of the numbers.
fn refresh(connection: &Connection, store: &ReferenceStore) -> Result<()> {
    let names: Vec<String> = store
        .sources
        .iter()
        .map(|source| quote_literal(&source.name.to_lowercase()))
        .collect();
    let known = format!("CAST([{}] AS VARCHAR[])", names.join(", "));
    connection.execute_batch(&format!(
        "DELETE FROM {REFERENCE_TABLE} WHERE NOT list_contains({known}, lower(source)); \
         DELETE FROM {ISSUES_TABLE} WHERE NOT list_contains({known}, lower(source_a)); \
         DELETE FROM {SOURCES_TABLE} WHERE NOT list_contains({known}, lower(source)); \
         DELETE FROM {ISSUES_TABLE} WHERE kind <> 'invalid_number'; \
         DELETE FROM {NUMBERS_TABLE};"
    ))?;
    for (position, source) in store.sources.iter().enumerate() {
        connection.execute(
            &format!("UPDATE {SOURCES_TABLE} SET position = ? WHERE lower(source) = lower(?)"),
            params![position as i64, source.name],
        )?;
    }
    let entries = read_entries(connection)?;
    let (issues, disputed) = find_issues(&entries);
    insert_rows(
        connection,
        ISSUES_TABLE,
        issues.iter().map(|issue| {
            issue_values(issue.kind, issue.ffa_nr, &issue.a, issue.b.as_ref(), &issue.detail)
        }),
    )?;
    let mut holders: BTreeMap<u32, BTreeSet<&str>> = BTreeMap::new();
    for entry in &entries {
        holders
            .entry(entry.number)
            .or_default()
            .insert(entry.side.source.as_str());
    }
    let statuses = holders.into_iter().map(|(number, sources)| {
        let status = if disputed.contains(&number) {
            "disputed"
        } else if sources.len() >= 2 {
            "confirmed"
        } else {
            "single"
        };
        vec![number.to_string(), literal(Some(status))]
    });
    insert_rows(connection, NUMBERS_TABLE, statuses)
}

/// The reference rows, sources in the store's order.
fn read_entries(connection: &Connection) -> Result<Vec<Entry>> {
    let mut statement = connection.prepare(&format!(
        "SELECT r.source, r.source_id, r.ffa_nr, r.name, r.street, r.postal_code, r.city \
         FROM {REFERENCE_TABLE} AS r LEFT JOIN {SOURCES_TABLE} AS s ON lower(s.source) = lower(r.source) \
         ORDER BY s.position NULLS LAST, r.rowid"
    ))?;
    let rows = statement.query_map([], |row| {
        let number: i64 = row.get(2)?;
        Ok(IssueSide {
            source: row.get(0)?,
            id: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            ffa: number.to_string(),
            name: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
            street: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
            postal_code: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
            city: row.get::<_, Option<String>>(6)?.unwrap_or_default(),
        })
    })?;
    rows.map(|side| {
        let side = side?;
        let key = PlaceKey::new(&Place {
            name: &side.name,
            street: &side.street,
            postal_code: &side.postal_code,
            city: &side.city,
        });
        Ok(Entry {
            number: side.ffa.parse().unwrap_or_default(),
            side,
            key,
        })
    })
    .collect()
}

/// The issues between reference rows, and the numbers they put in dispute.
fn find_issues(entries: &[Entry]) -> (Vec<ReferenceIssue>, HashSet<u32>) {
    let mut issues = Vec::new();
    let mut disputed = HashSet::new();
    for entry in entries {
        let digits = entry.number.to_string();
        if digits.len() != 4 && digits.len() != 7 {
            let (source, number, cinema) = (&entry.side.source, entry.number, describe(&entry.side));
            // Four digits of the cinema and two of the hall, typed into the cinema field.
            let detail = if digits.len() == 6 {
                format!(
                    "{source} has {number} for {cinema}. This looks like the number of a hall: hall {} of cinema {}. \
                     Enter the cinema's number in {source}.",
                    &digits[4..],
                    &digits[..4]
                )
            } else {
                format!(
                    "{source} has {number} for {cinema}. An FFA number has 4 digits, or 7 for an open-air venue; \
                     check this one in {source}."
                )
            };
            issues.push(ReferenceIssue {
                kind: IssueKind::UnusualNumber,
                ffa_nr: Some(entry.number),
                detail,
                a: entry.side.clone(),
                b: None,
            });
        }
    }

    let mut by_number: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        by_number.entry(entry.number).or_default().push(index);
    }
    for (number, holders) in &by_number {
        for (position, &i) in holders.iter().enumerate() {
            for &j in &holders[position + 1..] {
                let (a, b) = (&entries[i], &entries[j]);
                let comparison = compare(&a.key, &b.key);
                let verdict = comparison.verdict;
                let same_source = a.side.source.eq_ignore_ascii_case(&b.side.source);
                let (kind, detail) = if same_source && verdict != Verdict::Same {
                    (
                        IssueKind::NumberReused,
                        format!(
                            "{} has {number} for {} and for {}. Check which cinema the number belongs to.",
                            a.side.source,
                            describe(&a.side),
                            describe(&b.side)
                        ),
                    )
                // Agreeing names elsewhere are the operator's or a postal address, not another cinema.
                } else if !same_source && verdict == Verdict::Different && !comparison.names_agree() {
                    (
                        IssueKind::NumberDisputed,
                        format!(
                            "{} has {number} for {}; {} has it for {}.",
                            a.side.source,
                            describe(&a.side),
                            b.side.source,
                            describe(&b.side)
                        ),
                    )
                } else {
                    continue;
                };
                disputed.insert(*number);
                issues.push(ReferenceIssue {
                    kind,
                    ffa_nr: Some(*number),
                    detail,
                    a: a.side.clone(),
                    b: Some(b.side.clone()),
                });
            }
        }
    }

    let blocks: Vec<Vec<String>> = entries.iter().map(|entry| entry.key.blocks()).collect();
    let mut by_block: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, keys) in blocks.iter().enumerate() {
        for block in keys {
            by_block.entry(block.as_str()).or_default().push(index);
        }
    }
    let mut pairs = BTreeSet::new();
    for members in by_block.values() {
        for (position, &i) in members.iter().enumerate() {
            for &j in &members[position + 1..] {
                let (a, b) = (&entries[i], &entries[j]);
                if a.number != b.number && !a.side.source.eq_ignore_ascii_case(&b.side.source) {
                    pairs.insert((i.min(j), i.max(j)));
                }
            }
        }
    }
    for (i, j) in pairs {
        let (a, b) = (&entries[i], &entries[j]);
        if compare(&a.key, &b.key).verdict != Verdict::Same {
            continue;
        }
        disputed.insert(a.number);
        disputed.insert(b.number);
        issues.push(ReferenceIssue {
            kind: IssueKind::CinemaDisputed,
            ffa_nr: None,
            detail: format!(
                "{} has {} for {}; {} has {} for {}, which looks like the same cinema.",
                a.side.source,
                a.number,
                describe(&a.side),
                b.side.source,
                b.number,
                describe(&b.side)
            ),
            a: a.side.clone(),
            b: Some(b.side.clone()),
        });
    }
    (issues, disputed)
}

/// `Name, Street 1, 12345 City`, without empty parts and placeholders such as `<ohne>`.
pub(crate) fn describe(side: &IssueSide) -> String {
    let known = |text: &str| {
        let text = text.trim();
        (!text.is_empty() && !(text.starts_with('<') && text.ends_with('>'))).then(|| text.to_owned())
    };
    let town = [known(&side.postal_code), known(&side.city)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    let parts: Vec<String> = [known(&side.name), known(&side.street), known(&town)]
        .into_iter()
        .flatten()
        .collect();
    if parts.is_empty() {
        format!("the cinema with ID {}", side.id)
    } else {
        parts.join(", ")
    }
}

/// The values of one `matchduck_reference_issues` row, in the table's column order.
fn issue_values(
    kind: IssueKind,
    ffa_nr: Option<u32>,
    a: &IssueSide,
    b: Option<&IssueSide>,
    detail: &str,
) -> Vec<String> {
    let mut values = vec![
        literal(Some(kind.as_str())),
        ffa_nr.map_or("NULL".to_owned(), |number| number.to_string()),
    ];
    for side in [Some(a), b] {
        let field = |pick: fn(&IssueSide) -> &String| literal(side.map(|side| pick(side).as_str()));
        values.extend([
            field(|side| &side.source),
            field(|side| &side.id),
            field(|side| &side.ffa),
            field(|side| &side.name),
            field(|side| &side.street),
            field(|side| &side.postal_code),
            field(|side| &side.city),
        ]);
    }
    values.push(literal(Some(detail)));
    values
}

pub(crate) fn literal(text: Option<&str>) -> String {
    text.map_or("NULL".to_owned(), quote_literal)
}

/// Inserts SQL values a few hundred rows per statement: DuckDB runs one statement per row slowly.
pub(crate) fn insert_rows(
    connection: &Connection,
    target: &str,
    rows: impl Iterator<Item = Vec<String>>,
) -> Result<()> {
    let rows: Vec<String> = rows.map(|values| format!("({})", values.join(", "))).collect();
    for chunk in rows.chunks(500) {
        connection.execute_batch(&format!("INSERT INTO {target} VALUES {}", chunk.join(", ")))?;
    }
    Ok(())
}

fn read_issues(connection: &Connection) -> Result<Vec<ReferenceIssue>> {
    let order = ISSUE_KINDS
        .iter()
        .enumerate()
        .map(|(index, (_, name))| format!("WHEN '{name}' THEN {index}"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut statement = connection.prepare(&format!(
        "SELECT kind, ffa_nr, source_a, id_a, ffa_a, name_a, street_a, postal_code_a, city_a, \
                source_b, id_b, ffa_b, name_b, street_b, postal_code_b, city_b, detail \
         FROM {ISSUES_TABLE} \
         ORDER BY CASE kind {order} END, coalesce(ffa_nr, TRY_CAST(ffa_a AS INTEGER)), source_a, id_a, id_b"
    ))?;
    let rows = statement.query_map([], |row| {
        let text = |index: usize| -> duckdb::Result<String> {
            Ok(row.get::<_, Option<String>>(index)?.unwrap_or_default())
        };
        let side = |first: usize| -> duckdb::Result<IssueSide> {
            Ok(IssueSide {
                source: text(first)?,
                id: text(first + 1)?,
                ffa: text(first + 2)?,
                name: text(first + 3)?,
                street: text(first + 4)?,
                postal_code: text(first + 5)?,
                city: text(first + 6)?,
            })
        };
        let kind: String = row.get(0)?;
        let has_b = row.get::<_, Option<String>>(9)?.is_some();
        Ok((
            kind,
            row.get::<_, Option<i64>>(1)?,
            side(2)?,
            if has_b { Some(side(9)?) } else { None },
            text(16)?,
        ))
    })?;
    let mut issues = Vec::new();
    for row in rows {
        let (kind, ffa_nr, a, b, detail) = row?;
        let Some(kind) = IssueKind::parse(&kind) else {
            continue;
        };
        issues.push(ReferenceIssue {
            kind,
            ffa_nr: ffa_nr.and_then(|number| u32::try_from(number).ok()),
            detail,
            a,
            b,
        });
    }
    Ok(issues)
}

fn tables_exist(connection: &Connection) -> Result<bool> {
    let count: i64 = connection.query_row(
        "SELECT count(*) FROM duckdb_tables() \
         WHERE database_name = current_database() AND schema_name = 'main' AND table_name IN (?, ?, ?, ?)",
        params![REFERENCE_TABLE, ISSUES_TABLE, NUMBERS_TABLE, SOURCES_TABLE],
        |row| row.get(0),
    )?;
    Ok(count == 4)
}

/// `loaded_at` is UTC, as in the matrix: the bundled DuckDB has no ICU for time zones.
/// The view takes a number's cinema from the row that has a postal code, else from the
/// first source in order.
fn ensure_tables(connection: &Connection) -> Result<()> {
    connection.execute_batch(&format!(
        "CREATE TABLE IF NOT EXISTS {REFERENCE_TABLE} ( \
             source VARCHAR NOT NULL, source_table VARCHAR NOT NULL, source_id VARCHAR, ffa_nr INTEGER NOT NULL, \
             name VARCHAR, street VARCHAR, postal_code VARCHAR, city VARCHAR, loaded_at TIMESTAMP NOT NULL); \
         CREATE TABLE IF NOT EXISTS {ISSUES_TABLE} ( \
             kind VARCHAR NOT NULL, ffa_nr INTEGER, \
             source_a VARCHAR NOT NULL, id_a VARCHAR, ffa_a VARCHAR, name_a VARCHAR, street_a VARCHAR, \
             postal_code_a VARCHAR, city_a VARCHAR, \
             source_b VARCHAR, id_b VARCHAR, ffa_b VARCHAR, name_b VARCHAR, street_b VARCHAR, \
             postal_code_b VARCHAR, city_b VARCHAR, detail VARCHAR NOT NULL); \
         CREATE TABLE IF NOT EXISTS {NUMBERS_TABLE} (ffa_nr INTEGER NOT NULL, status VARCHAR NOT NULL); \
         CREATE TABLE IF NOT EXISTS {SOURCES_TABLE} ( \
             source VARCHAR NOT NULL, position INTEGER NOT NULL, cinemas BIGINT NOT NULL, \
             with_number BIGINT NOT NULL, distinct_numbers BIGINT NOT NULL, loaded_at TIMESTAMP NOT NULL); \
         CREATE OR REPLACE VIEW {REFERENCE_VIEW} AS \
         WITH ordered AS ( \
             SELECT r.*, r.rowid AS row_order, s.position \
             FROM {REFERENCE_TABLE} AS r LEFT JOIN {SOURCES_TABLE} AS s ON lower(s.source) = lower(r.source)), \
         chosen AS ( \
             SELECT * FROM ordered \
             QUALIFY row_number() OVER (PARTITION BY ffa_nr ORDER BY postal_code IS NULL, position NULLS LAST, row_order) = 1), \
         holders AS ( \
             SELECT ffa_nr, string_agg(source, ', ' ORDER BY position NULLS LAST, source) AS sources \
             FROM (SELECT DISTINCT ffa_nr, source, position FROM ordered) GROUP BY ffa_nr) \
         SELECT chosen.ffa_nr, chosen.name, chosen.street, chosen.postal_code, chosen.city, holders.sources, numbers.status \
         FROM chosen JOIN holders USING (ffa_nr) LEFT JOIN {NUMBERS_TABLE} AS numbers USING (ffa_nr) \
         ORDER BY chosen.ffa_nr;"
    ))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theater_source::FlatColumns;

    const TABLES: &str = "CREATE TABLE sharc_kino (\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, \"Straße\" VARCHAR, \
            Stadt VARCHAR, \"FFA ID\" VARCHAR); \
         INSERT INTO sharc_kino VALUES \
             (1, 'Scala', 'Klosterstr. 5', 'Warendorf', '1004'), \
             (2, 'FT Thalia / Hollywood (Cineplex)', 'Moritzstr. 6', 'Wiesbaden', ' 2641'), \
             (3, 'Lichtblick', 'Süderstr. 22', 'Heide', '3000'), \
             (4, 'Filmhaus', 'Mainzer Str. 8', 'Saarbrücken', '6001'), \
             (5, 'Kino X', 'Weg 1', 'Ulm', '4-2-2'), \
             (6, 'Rex', 'Hauptstr. 1', 'Bonn', '419'), \
             (8, 'Ohne Nummer', 'Markt 2', 'Kiel', '-'); \
         CREATE TABLE sharc_saal (\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, Strasse VARCHAR, Stadt VARCHAR, \
            \"Kino FFA ID\" INTEGER, \"Saal Name\" VARCHAR); \
         INSERT INTO sharc_saal VALUES \
             (3, 'Lichtblick', 'Süderstr. 22', 'Heide', 3000, 'Saal 1'), \
             (3, 'Lichtblick', 'Süderstr. 22', 'Heide', 3000, 'Saal 2'), \
             (7, 'Capitol', 'Biegenstr. 8', 'Marburg', 7000, 'Saal 1'); \
         CREATE TABLE tobis_Theater (TheaterID INTEGER, Theater VARCHAR, AdresseID INTEGER, FFANr INTEGER); \
         INSERT INTO tobis_Theater VALUES (101, 'Scala-Studio Filmtheater', 1, 1004), (102, 'Kino am Tegernsee', 2, 2641), \
             (103, 'EM', 3, 5000), (104, 'Gloria', 3, 5000), (105, 'Filmhaus Saarbrücken', 4, 6002), (106, 'Open Air', 0, 0); \
         CREATE TABLE tobis_Adresse (AdresseID INTEGER, Strasse VARCHAR, PLZ VARCHAR, OrtID INTEGER); \
         INSERT INTO tobis_Adresse VALUES (0, '<ohne>', '', 0), (1, 'Klosterstraße 5', '48231', 1), \
             (2, 'Karl-Theodor-Str. 63', '83700', 2), (3, 'Bolzstr. 4', '70173', 3), (4, 'Mainzer Straße 8', '66111', 4); \
         CREATE TABLE tobis_Ort (OrtID INTEGER, Ort VARCHAR); \
         INSERT INTO tobis_Ort VALUES (0, '<ohne Ort>'), (1, 'Warendorf'), (2, 'Rottach-Egern'), (3, 'Stuttgart'), \
             (4, 'Saarbrücken');";

    fn database() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(TABLES).unwrap();
        connection
    }

    fn sheet(table: &str, ffa: &str, street: &str) -> TheaterSource {
        TheaterSource::Flat {
            table: table.into(),
            columns: FlatColumns {
                id: "Kino ID".into(),
                name: "Kino Name".into(),
                ffa: ffa.into(),
                street: Some(street.into()),
                postal_code: None,
                city: Some("Stadt".into()),
            },
        }
    }

    fn sharc() -> ReferenceSource {
        ReferenceSource {
            name: "SHARC".into(),
            tables: vec![
                sheet("sharc_kino", "FFA ID", "Straße"),
                sheet("sharc_saal", "Kino FFA ID", "Strasse"),
            ],
        }
    }

    fn tobis() -> ReferenceSource {
        ReferenceSource {
            name: "TOBIS".into(),
            tables: vec![TheaterSource::Vs {
                theater: "tobis_Theater".into(),
                address: "tobis_Adresse".into(),
                city: "tobis_Ort".into(),
            }],
        }
    }

    fn set(connection: &Connection, store: &mut ReferenceStore, source: ReferenceSource) {
        let name = source.name.clone();
        store.set(source).unwrap();
        load(connection, store, Some(&name)).unwrap();
    }

    fn both() -> (Connection, ReferenceStore) {
        let connection = database();
        let mut store = ReferenceStore::default();
        set(&connection, &mut store, sharc());
        set(&connection, &mut store, tobis());
        (connection, store)
    }

    fn texts(connection: &Connection, sql: &str) -> Vec<String> {
        let mut statement = connection.prepare(sql).unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<duckdb::Result<_>>()
            .unwrap()
    }

    fn issue_lines(overview: &ReferenceOverview) -> Vec<String> {
        overview
            .issues
            .iter()
            .map(|issue| {
                let side = |side: &IssueSide| format!("{}:{}={}", side.source, side.id, side.ffa);
                format!(
                    "{} {} {} {}",
                    issue.kind.as_str(),
                    issue.ffa_nr.map(|number| number.to_string()).unwrap_or("-".into()),
                    side(&issue.a),
                    issue.b.as_ref().map(side).unwrap_or("-".into())
                )
            })
            .collect()
    }

    fn sources(overview: &ReferenceOverview) -> Vec<String> {
        overview
            .sources
            .iter()
            .map(|source| {
                format!(
                    "{} {} cinemas, {} with number, {} numbers, loaded {}, missing [{}]",
                    source.name,
                    source.cinemas,
                    source.with_number,
                    source.distinct_numbers,
                    source.loaded_at.is_some(),
                    source.missing_tables.join(", ")
                )
            })
            .collect()
    }

    #[test]
    fn two_sources_give_statuses_and_every_issue_kind_with_its_sides() {
        let (connection, store) = both();

        let overview = overview(&connection, &store).unwrap();

        assert_eq!(
            sources(&overview),
            [
                "SHARC 8 cinemas, 6 with number, 6 numbers, loaded true, missing []",
                "TOBIS 6 cinemas, 5 with number, 4 numbers, loaded true, missing []",
            ]
        );
        let numbers = &overview.numbers;
        assert_eq!(
            (numbers.total, numbers.confirmed, numbers.single, numbers.disputed),
            (8, 1, 3, 4)
        );
        assert_eq!(
            texts(
                &connection,
                "SELECT ffa_nr || ' ' || status FROM matchduck_reference_numbers ORDER BY ffa_nr"
            ),
            [
                "419 single", "1004 confirmed", "2641 disputed", "3000 single", "5000 disputed",
                "6001 disputed", "6002 disputed", "7000 single",
            ]
        );
        assert_eq!(
            issue_lines(&overview),
            [
                "invalid_number - SHARC:5=4-2-2 -",
                "unusual_number 419 SHARC:6=419 -",
                "number_reused 5000 TOBIS:103=5000 TOBIS:104=5000",
                "number_disputed 2641 SHARC:2=2641 TOBIS:102=2641",
                "cinema_disputed - SHARC:4=6001 TOBIS:105=6002",
            ]
        );
        let details: Vec<&str> = overview.issues.iter().map(|issue| issue.detail.as_str()).collect();
        assert_eq!(
            details,
            [
                "SHARC has \"4-2-2\" as the FFA number of Kino X, Weg 1, Ulm, which isn't a number. \
                 The row is left out of the reference; correct the number in SHARC.",
                "SHARC has 419 for Rex, Hauptstr. 1, Bonn. An FFA number has 4 digits, or 7 for an \
                 open-air venue; check this one in SHARC.",
                "TOBIS has 5000 for EM, Bolzstr. 4, 70173 Stuttgart and for Gloria, Bolzstr. 4, 70173 Stuttgart. \
                 Check which cinema the number belongs to.",
                "SHARC has 2641 for FT Thalia / Hollywood (Cineplex), Moritzstr. 6, Wiesbaden; TOBIS has it \
                 for Kino am Tegernsee, Karl-Theodor-Str. 63, 83700 Rottach-Egern.",
                "SHARC has 6001 for Filmhaus, Mainzer Str. 8, Saarbrücken; TOBIS has 6002 for Filmhaus \
                 Saarbrücken, Mainzer Straße 8, 66111 Saarbrücken, which looks like the same cinema.",
            ]
        );
        let disputed = overview.issues.last().unwrap();
        let b = disputed.b.as_ref().unwrap();
        assert_eq!(
            (disputed.a.name.as_str(), disputed.a.postal_code.as_str(), b.street.as_str(), b.postal_code.as_str()),
            ("Filmhaus", "", "Mainzer Straße 8", "66111")
        );
    }

    #[test]
    fn the_view_takes_the_row_with_a_postal_code_and_lists_the_sources() {
        let (connection, _) = both();

        let rows = texts(
            &connection,
            "SELECT concat_ws(' | ', ffa_nr, name, street, coalesce(postal_code, '∅'), city, sources, status) \
             FROM ffa_reference WHERE ffa_nr IN (1004, 3000)",
        );

        assert_eq!(
            rows,
            [
                "1004 | Scala-Studio Filmtheater | Klosterstraße 5 | 48231 | Warendorf | SHARC, TOBIS | confirmed",
                "3000 | Lichtblick | Süderstr. 22 | ∅ | Heide | SHARC | single",
            ]
        );
    }

    #[test]
    fn a_source_with_two_tables_counts_a_cinema_once_and_hall_rows_collapse() {
        let (connection, _) = both();

        let rows = texts(
            &connection,
            "SELECT source_id || ' ' || ffa_nr || ' ' || source_table FROM matchduck_reference \
             WHERE source = 'SHARC' ORDER BY ffa_nr",
        );

        assert_eq!(
            rows,
            [
                "6 419 sharc_kino",
                "1 1004 sharc_kino",
                "2 2641 sharc_kino",
                "3 3000 sharc_kino",
                "4 6001 sharc_kino",
                "7 7000 sharc_saal",
            ]
        );
    }

    #[test]
    fn setting_a_source_again_replaces_its_rows_and_removing_it_drops_rows_and_issues() {
        let (connection, mut store) = both();

        set(
            &connection,
            &mut store,
            ReferenceSource {
                name: "sharc".into(),
                tables: vec![sheet("sharc_saal", "Kino FFA ID", "Strasse")],
            },
        );
        assert_eq!(
            texts(
                &connection,
                "SELECT source || ' ' || source_id FROM matchduck_reference WHERE lower(source) = 'sharc' ORDER BY 1"
            ),
            ["sharc 3", "sharc 7"]
        );
        let overview_after_set = overview(&connection, &store).unwrap();
        assert_eq!(overview_after_set.sources[0].name, "sharc");
        assert_eq!(
            issue_lines(&overview_after_set),
            ["number_reused 5000 TOBIS:103=5000 TOBIS:104=5000"]
        );

        store.remove("SHARC");
        remove_missing(&connection, &store).unwrap();

        let after = overview(&connection, &store).unwrap();
        assert_eq!(
            sources(&after),
            ["TOBIS 6 cinemas, 5 with number, 4 numbers, loaded true, missing []"]
        );
        assert_eq!(
            texts(&connection, "SELECT DISTINCT source FROM matchduck_reference"),
            ["TOBIS"]
        );
        assert_eq!(
            texts(
                &connection,
                "SELECT ffa_nr || ' ' || status FROM ffa_reference WHERE ffa_nr IN (1004, 2641, 5000)"
            ),
            ["1004 single", "2641 single", "5000 disputed"]
        );
    }

    #[test]
    fn a_number_on_one_name_in_two_towns_is_no_dispute_and_six_digits_read_as_a_hall() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE a_kino (\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, \"Straße\" VARCHAR, Stadt VARCHAR, \"FFA ID\" VARCHAR); \
                 INSERT INTO a_kino VALUES (1, 'Central', 'Markt 1', 'Ulm', '1234'), (2, 'Rex', 'Hauptstr. 1', 'Bonn', '2345'), \
                     (3, 'Lux', 'Ring 2', 'Kiel', '231404'), (4, 'Apollo', 'Weg 3', 'Hof', '15130'); \
                 CREATE TABLE b_kino AS SELECT * FROM a_kino WHERE false; \
                 INSERT INTO b_kino VALUES (1, 'Central Kino', 'Hauptstr. 9', 'Bonn', '1234'), (2, 'Capitol', 'Lindenstr. 5', 'Jena', '2345');",
            )
            .unwrap();
        let mut store = ReferenceStore::default();
        for (name, table) in [("A", "a_kino"), ("B", "b_kino")] {
            set(&connection, &mut store, ReferenceSource { name: name.into(), tables: vec![sheet(table, "FFA ID", "Straße")] });
        }

        let overview = overview(&connection, &store).unwrap();

        assert_eq!(
            issue_lines(&overview),
            [
                "unusual_number 15130 A:4=15130 -",
                "unusual_number 231404 A:3=231404 -",
                "number_disputed 2345 A:2=2345 B:2=2345",
            ]
        );
        assert_eq!(
            texts(&connection, "SELECT ffa_nr || ' ' || status FROM matchduck_reference_numbers WHERE ffa_nr IN (1234, 2345) ORDER BY 1"),
            ["1234 confirmed", "2345 disputed"]
        );
        let details: Vec<&str> = overview.issues[..2].iter().map(|issue| issue.detail.as_str()).collect();
        assert_eq!(
            details,
            [
                "A has 15130 for Apollo, Weg 3, Hof. An FFA number has 4 digits, or 7 for an open-air venue; check this one in A.",
                "A has 231404 for Lux, Ring 2, Kiel. This looks like the number of a hall: hall 04 of cinema 2314. \
                 Enter the cinema's number in A.",
            ]
        );
    }

    #[test]
    fn the_overview_creates_nothing_and_sources_need_a_name_and_tables() {
        let connection = database();
        let mut store = ReferenceStore::default();

        let empty = overview(&connection, &store).unwrap();

        assert!(empty.sources.is_empty() && empty.issues.is_empty());
        assert!(!tables_exist(&connection).unwrap());
        let errors = [
            ReferenceSource { name: " ".into(), tables: vec![sheet("sharc_kino", "FFA ID", "Straße")] },
            ReferenceSource { name: "SHARC".into(), tables: Vec::new() },
        ]
        .map(|source| store.set(source).unwrap_err().to_string());
        assert_eq!(
            errors,
            [
                "Give the reference source a name, such as SHARC.",
                "Choose at least one table for the reference source SHARC.",
            ]
        );
    }
}

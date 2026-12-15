//! Relations between tables, such as `Theater.AdresseID → Adresse.AdresseID`. matchduck
//! keeps them in `relations.json` and writes each one into the database as a foreign key
//! when the data allows it, so tools such as Beekeeper can follow them.
//!
//! DuckDB can't add a foreign key to an existing table, and can't drop or replace a table
//! that a key points to. So matchduck owns every primary, unique, and foreign key in the
//! database: to change them, it rebuilds the tables involved in one transaction.

use std::collections::{BTreeMap, BTreeSet};

use duckdb::Connection;
use serde::{Deserialize, Serialize};

use crate::catalog::{Catalog, Table, quote_identifier};
#[cfg(test)]
use crate::database::in_transaction;
use crate::error::{Error, Result};

/// Shown for orphans and duplicates; enough to find the rows, short enough to read.
const EXAMPLE_COUNT: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Relation {
    pub table: String,
    pub column: String,
    pub ref_table: String,
    pub ref_column: String,
}

impl Relation {
    /// DuckDB's names are case-insensitive, so `theater.adresseid` is the same relation.
    fn same_as(&self, other: &Relation) -> bool {
        self.table.eq_ignore_ascii_case(&other.table)
            && self.column.eq_ignore_ascii_case(&other.column)
            && self.ref_table.eq_ignore_ascii_case(&other.ref_table)
            && self.ref_column.eq_ignore_ascii_case(&other.ref_column)
    }
}

/// The content of `relations.json`: the relations the user confirmed, and the suggestions
/// they dismissed, so those don't come back.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RelationStore {
    pub relations: Vec<Relation>,
    pub dismissed: Vec<Relation>,
}

impl RelationStore {
    pub fn add(&mut self, relation: Relation) {
        self.dismissed
            .retain(|dismissed| !dismissed.same_as(&relation));
        if !self.relations.iter().any(|known| known.same_as(&relation)) {
            self.relations.push(relation);
        }
    }

    pub fn remove(&mut self, relation: &Relation) {
        self.relations.retain(|known| !known.same_as(relation));
    }

    pub fn dismiss(&mut self, relation: Relation) {
        if !self
            .dismissed
            .iter()
            .any(|dismissed| dismissed.same_as(&relation))
        {
            self.dismissed.push(relation);
        }
    }

    fn knows(&self, relation: &Relation) -> bool {
        self.relations
            .iter()
            .chain(&self.dismissed)
            .any(|known| known.same_as(relation))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationStatus {
    #[serde(flatten)]
    pub relation: Relation,
    /// True when the database holds the foreign key.
    pub has_key: bool,
    /// Why the relation can't be a foreign key; None when it can.
    pub problem: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationsOverview {
    pub relations: Vec<RelationStatus>,
    pub suggestions: Vec<Relation>,
}

pub fn overview(connection: &Connection, store: &RelationStore) -> Result<RelationsOverview> {
    let catalog = Catalog::read(connection)?;
    let keys = Keys::read(connection)?;
    let checked = check_relations(connection, &catalog, &store.relations)?;
    let relations = store
        .relations
        .iter()
        .zip(checked)
        .map(|(relation, check)| RelationStatus {
            relation: relation.clone(),
            has_key: match &check {
                Ok(canonical) => keys.foreign_keys.iter().any(|key| key.same_as(canonical)),
                Err(_) => false,
            },
            problem: check.err(),
        })
        .collect();
    Ok(RelationsOverview {
        relations,
        suggestions: suggestions(&catalog, store),
    })
}

/// Makes the database's keys match `relations`: a foreign key for every relation the data
/// allows, a primary key (or unique key) on every column a foreign key points to, and no
/// other keys. Does nothing when the keys already match.
#[cfg(test)]
pub fn apply_keys(connection: &Connection, relations: &[Relation]) -> Result<()> {
    in_transaction(connection, || apply_keys_in_transaction(connection, relations))
}

pub fn apply_keys_in_transaction(connection: &Connection, relations: &[Relation]) -> Result<()> {
    let catalog = Catalog::read(connection)?;
    let current = Keys::read(connection)?;
    let wanted = Keys::wanted(
        check_relations(connection, &catalog, relations)?
            .into_iter()
            .filter_map(|check| check.ok())
            .collect(),
    );
    if current.matches(&wanted) {
        return Ok(());
    }
    let rebuilt: BTreeSet<String> = current.tables().union(&wanted.tables()).cloned().collect();
    let tables: Vec<&Table> = rebuilt
        .iter()
        .filter_map(|name| catalog.table(name))
        .collect();
    rebuild(connection, &tables, &current, &wanted)
}

/// Proposes `X.AdresseID → Adresse.AdresseID` wherever a column is named after another
/// table plus `ID` and that table has a column of the same name. A table name matches
/// when it equals the name or one of its `_` parts does, so exports such as
/// `dbo_Adresse_2026_12_07` match too. When a match comes from the same source, that is,
/// shares the first `_` part (`sharc_Theater` and `sharc_Adresse`), matches from other
/// sources aren't suggested.
pub fn suggestions(catalog: &Catalog, store: &RelationStore) -> Vec<Relation> {
    let mut found = Vec::new();
    for table in &catalog.tables {
        for column in &table.columns {
            // `sharc_Adresse.AdresseID` is the table's own key, not a reference.
            let Some(stem) =
                id_stem(&column.name).filter(|stem| !table_name_matches(&table.name, stem))
            else {
                continue;
            };
            let candidates: Vec<Relation> = catalog
                .tables
                .iter()
                .filter(|target| {
                    !target.name.eq_ignore_ascii_case(&table.name)
                        && table_name_matches(&target.name, stem)
                })
                .filter_map(|target| {
                    Some(Relation {
                        table: table.name.clone(),
                        column: column.name.clone(),
                        ref_table: target.name.clone(),
                        ref_column: target.column(&column.name)?.name.clone(),
                    })
                })
                .collect();
            let same_source = candidates
                .iter()
                .any(|candidate| same_source(&candidate.table, &candidate.ref_table));
            found.extend(candidates.into_iter().filter(|candidate| {
                (!same_source || self::same_source(&candidate.table, &candidate.ref_table))
                    && !store.knows(candidate)
            }));
        }
    }
    found
}

pub(crate) fn same_source(table: &str, other: &str) -> bool {
    let source = |name: &str| name.split('_').next().unwrap_or_default().to_lowercase();
    source(table) == source(other)
}

fn id_stem(column: &str) -> Option<&str> {
    let split = column.len().checked_sub(2)?;
    let (stem, suffix) = (column.get(..split)?, column.get(split..)?);
    (suffix.eq_ignore_ascii_case("id") && !stem.is_empty()).then_some(stem)
}

pub(crate) fn table_name_matches(table: &str, stem: &str) -> bool {
    table.eq_ignore_ascii_case(stem) || table.split('_').any(|part| part.eq_ignore_ascii_case(stem))
}

/// For each relation: the relation with the catalog's spelling of its names when the data
/// allows a foreign key, else the reason why not.
fn check_relations(
    connection: &Connection,
    catalog: &Catalog,
    relations: &[Relation],
) -> Result<Vec<std::result::Result<Relation, String>>> {
    let mut checked = relations
        .iter()
        .map(|relation| check_data(connection, catalog, relation))
        .collect::<Result<Vec<_>>>()?;
    let usable: Vec<Relation> = checked
        .iter()
        .filter_map(|check| check.clone().ok())
        .collect();
    for check in &mut checked {
        if let Ok(relation) = check
            && is_in_cycle(relation, &usable)
        {
            *check = Err(format!(
                "{} and {} point at each other in a circle; DuckDB can't create keys for that.",
                relation.table, relation.ref_table
            ));
        }
    }
    Ok(checked)
}

fn check_data(
    connection: &Connection,
    catalog: &Catalog,
    relation: &Relation,
) -> Result<std::result::Result<Relation, String>> {
    let Some(table) = catalog.table(&relation.table) else {
        return Ok(Err(format!("The table {} doesn't exist.", relation.table)));
    };
    let Some(column) = table.column(&relation.column) else {
        return Ok(Err(format!(
            "{} has no column {}.",
            table.name, relation.column
        )));
    };
    let Some(ref_table) = catalog.table(&relation.ref_table) else {
        return Ok(Err(format!(
            "The table {} doesn't exist.",
            relation.ref_table
        )));
    };
    let Some(ref_column) = ref_table.column(&relation.ref_column) else {
        return Ok(Err(format!(
            "{} has no column {}.",
            ref_table.name, relation.ref_column
        )));
    };
    let canonical = Relation {
        table: table.name.clone(),
        column: column.name.clone(),
        ref_table: ref_table.name.clone(),
        ref_column: ref_column.name.clone(),
    };
    if column.data_type != ref_column.data_type {
        return Ok(Err(format!(
            "{}.{} is {}, but {}.{} is {}; a key needs the same type on both sides.",
            table.name,
            column.name,
            column.data_type,
            ref_table.name,
            ref_column.name,
            ref_column.data_type
        )));
    }
    let empty = count(
        connection,
        &format!(
            "SELECT count(*) FROM {} WHERE {} IS NULL",
            quote_identifier(&ref_table.name),
            quote_identifier(&ref_column.name)
        ),
    )?;
    if empty > 0 {
        return Ok(Err(format!(
            "{}.{} is empty in {}; a key needs a value in every row.",
            ref_table.name,
            ref_column.name,
            plural(empty, "row", "rows")
        )));
    }
    let duplicates = format!(
        "SELECT CAST({column} AS VARCHAR) FROM {table} GROUP BY {column} HAVING count(*) > 1 ORDER BY {column}",
        table = quote_identifier(&ref_table.name),
        column = quote_identifier(&ref_column.name),
    );
    let duplicate_count = count(connection, &format!("SELECT count(*) FROM ({duplicates})"))?;
    if duplicate_count > 0 {
        return Ok(Err(format!(
            "{} {} more than once in {}.{}, for example {}; a key needs unique values.",
            plural(duplicate_count, "value", "values"),
            if duplicate_count == 1 {
                "occurs"
            } else {
                "occur"
            },
            ref_table.name,
            ref_column.name,
            examples(connection, &duplicates)?
        )));
    }
    let orphans = format!(
        "FROM {table} AS referencing WHERE referencing.{column} IS NOT NULL \
         AND NOT EXISTS (SELECT 1 FROM {target_table} AS referenced \
                         WHERE referenced.{target_column} = referencing.{column})",
        table = quote_identifier(&table.name),
        column = quote_identifier(&column.name),
        target_table = quote_identifier(&ref_table.name),
        target_column = quote_identifier(&ref_column.name),
    );
    let orphan_count = count(connection, &format!("SELECT count(*) {orphans}"))?;
    if orphan_count > 0 {
        let values = format!(
            "SELECT DISTINCT CAST(referencing.{column} AS VARCHAR) {orphans} ORDER BY 1",
            column = quote_identifier(&column.name),
        );
        return Ok(Err(format!(
            "{} has {} whose {} has no match in {}.{}, for example {}.",
            table.name,
            plural(orphan_count, "row", "rows"),
            column.name,
            ref_table.name,
            ref_column.name,
            examples(connection, &values)?
        )));
    }
    Ok(Ok(canonical))
}

fn plural(count: u64, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn count(connection: &Connection, sql: &str) -> Result<u64> {
    let count: i64 = connection.query_row(sql, [], |row| row.get(0))?;
    Ok(count.max(0) as u64)
}

/// The first few values of a one-column query, joined for a message.
fn examples(connection: &Connection, sql: &str) -> Result<String> {
    let mut statement = connection.prepare(&format!("{sql} LIMIT {EXAMPLE_COUNT}"))?;
    let values = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<duckdb::Result<Vec<_>>>()?;
    Ok(values.join(", "))
}

/// True when `relation.ref_table` leads back to `relation.table` through `relations`.
/// A table that points at itself is no cycle: DuckDB creates such a key in one statement.
fn is_in_cycle(relation: &Relation, relations: &[Relation]) -> bool {
    if relation.table.eq_ignore_ascii_case(&relation.ref_table) {
        return false;
    }
    let mut seen = BTreeSet::new();
    let mut pending = vec![relation.ref_table.to_lowercase()];
    while let Some(table) = pending.pop() {
        if table == relation.table.to_lowercase() {
            return true;
        }
        if !seen.insert(table.clone()) {
            continue;
        }
        pending.extend(
            relations
                .iter()
                .filter(|next| next.table.to_lowercase() == table)
                .map(|next| next.ref_table.to_lowercase()),
        );
    }
    false
}

/// The primary, unique, and foreign keys of schema `main`, as single columns. A key over
/// several columns, which matchduck never creates, makes [`Keys::matches`] fail, so the
/// next rebuild removes it.
#[derive(Default)]
struct Keys {
    /// `(table, column)` pairs, lowercase, with a primary or unique key.
    key_columns: BTreeSet<(String, String)>,
    foreign_keys: Vec<Relation>,
    has_multi_column_key: bool,
}

impl Keys {
    fn read(connection: &Connection) -> Result<Keys> {
        let mut statement = connection.prepare(
            "SELECT table_name, constraint_type, constraint_column_names[1], len(constraint_column_names), \
                    referenced_table, referenced_column_names[1] \
             FROM duckdb_constraints() \
             WHERE database_name = current_database() AND schema_name = 'main' \
               AND constraint_type IN ('PRIMARY KEY', 'UNIQUE', 'FOREIGN KEY')",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })?;
        let mut keys = Keys::default();
        for row in rows {
            let (table, kind, column, column_count, ref_table, ref_column) = row?;
            keys.has_multi_column_key |= column_count != 1;
            match (kind.as_str(), ref_table, ref_column) {
                ("FOREIGN KEY", Some(ref_table), Some(ref_column)) => {
                    keys.foreign_keys.push(Relation {
                        table,
                        column,
                        ref_table,
                        ref_column,
                    })
                }
                _ => {
                    keys.key_columns
                        .insert((table.to_lowercase(), column.to_lowercase()));
                }
            }
        }
        Ok(keys)
    }

    fn wanted(relations: Vec<Relation>) -> Keys {
        let mut keys = Keys::default();
        for relation in relations {
            keys.key_columns.insert((
                relation.ref_table.to_lowercase(),
                relation.ref_column.to_lowercase(),
            ));
            if !keys
                .foreign_keys
                .iter()
                .any(|known| known.same_as(&relation))
            {
                keys.foreign_keys.push(relation);
            }
        }
        keys
    }

    fn matches(&self, other: &Keys) -> bool {
        let lowercase = |keys: &Keys| -> BTreeSet<[String; 4]> {
            keys.foreign_keys
                .iter()
                .map(|key| {
                    [&key.table, &key.column, &key.ref_table, &key.ref_column]
                        .map(|name| name.to_lowercase())
                })
                .collect()
        };
        !self.has_multi_column_key
            && !other.has_multi_column_key
            && self.key_columns == other.key_columns
            && lowercase(self) == lowercase(other)
    }

    /// Every table that holds a key or that a foreign key points to, lowercase.
    fn tables(&self) -> BTreeSet<String> {
        self.key_columns
            .iter()
            .map(|(table, _)| table.clone())
            .chain(
                self.foreign_keys
                    .iter()
                    .flat_map(|key| [key.table.to_lowercase(), key.ref_table.to_lowercase()]),
            )
            .collect()
    }

    fn key_columns_of<'a>(&self, table: &'a Table) -> Vec<&'a str> {
        table
            .columns
            .iter()
            .filter(|column| {
                self.key_columns
                    .contains(&(table.name.to_lowercase(), column.name.to_lowercase()))
            })
            .map(|column| column.name.as_str())
            .collect()
    }
}

/// Copies each table aside, drops the tables (tables with foreign keys first), and creates
/// them again with the wanted keys (referenced tables first) before copying the rows back.
fn rebuild(
    connection: &Connection,
    tables: &[&Table],
    current: &Keys,
    wanted: &Keys,
) -> Result<()> {
    let names: Vec<String> = tables.iter().map(|table| table.name.clone()).collect();
    let copies: BTreeMap<String, String> = names
        .iter()
        .enumerate()
        .map(|(index, name)| (name.to_lowercase(), format!("matchduck_copy_{index}")))
        .collect();
    for table in tables {
        connection.execute_batch(&format!(
            "CREATE TEMP TABLE {} AS SELECT * FROM {}",
            quote_identifier(&copies[&table.name.to_lowercase()]),
            quote_identifier(&table.name)
        ))?;
    }
    for name in dependency_order(&names, &current.foreign_keys, Order::ReferencingFirst)? {
        connection.execute_batch(&format!("DROP TABLE {}", quote_identifier(&name)))?;
    }
    for name in dependency_order(&names, &wanted.foreign_keys, Order::ReferencedFirst)? {
        let Some(table) = tables.iter().find(|table| table.name == name) else {
            continue;
        };
        connection.execute_batch(&create_table_sql(table, wanted))?;
        let copy = quote_identifier(&copies[&name.to_lowercase()]);
        connection.execute_batch(&format!(
            "INSERT INTO {} SELECT * FROM {copy}; DROP TABLE {copy};",
            quote_identifier(&name)
        ))?;
    }
    Ok(())
}

fn create_table_sql(table: &Table, wanted: &Keys) -> String {
    let mut parts: Vec<String> = table
        .columns
        .iter()
        .map(|column| {
            let mut definition = format!("{} {}", quote_identifier(&column.name), column.data_type);
            if !column.nullable {
                definition.push_str(" NOT NULL");
            }
            if let Some(default) = &column.default {
                definition.push_str(&format!(" DEFAULT {default}"));
            }
            definition
        })
        .collect();
    // A table can only have one primary key; further referenced columns become unique keys.
    for (index, column) in wanted.key_columns_of(table).into_iter().enumerate() {
        let kind = if index == 0 { "PRIMARY KEY" } else { "UNIQUE" };
        parts.push(format!("{kind} ({})", quote_identifier(column)));
    }
    for key in wanted
        .foreign_keys
        .iter()
        .filter(|key| key.table.eq_ignore_ascii_case(&table.name))
    {
        parts.push(format!(
            "FOREIGN KEY ({}) REFERENCES {} ({})",
            quote_identifier(&key.column),
            quote_identifier(&key.ref_table),
            quote_identifier(&key.ref_column)
        ));
    }
    format!(
        "CREATE TABLE {} ({})",
        quote_identifier(&table.name),
        parts.join(", ")
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Order {
    ReferencingFirst,
    ReferencedFirst,
}

/// Sorts `names` so no table comes before one it depends on. Keys to tables outside
/// `names` and keys of a table to itself don't constrain the order.
fn dependency_order(names: &[String], keys: &[Relation], order: Order) -> Result<Vec<String>> {
    let mut remaining: Vec<String> = names.to_vec();
    let mut sorted = Vec::new();
    while !remaining.is_empty() {
        let position = remaining.iter().position(|candidate| {
            !keys.iter().any(|key| {
                let (before, after) = match order {
                    Order::ReferencingFirst => (&key.table, &key.ref_table),
                    Order::ReferencedFirst => (&key.ref_table, &key.table),
                };
                after.eq_ignore_ascii_case(candidate)
                    && !before.eq_ignore_ascii_case(candidate)
                    && remaining
                        .iter()
                        .any(|other| other.eq_ignore_ascii_case(before))
            })
        });
        let Some(position) = position else {
            return Err(Error::KeyCycle(remaining.join(", ")));
        };
        sorted.push(remaining.remove(position));
    }
    Ok(sorted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relation(table: &str, column: &str, ref_table: &str, ref_column: &str) -> Relation {
        Relation {
            table: table.into(),
            column: column.into(),
            ref_table: ref_table.into(),
            ref_column: ref_column.into(),
        }
    }

    fn database(sql: &str) -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(sql).unwrap();
        connection
    }

    fn constraints(connection: &Connection) -> Vec<String> {
        let mut statement = connection
            .prepare(
                "SELECT table_name || ' ' || constraint_type || ' ' || array_to_string(constraint_column_names, ',') \
                 || coalesce(' -> ' || referenced_table, '') FROM duckdb_constraints() \
                 WHERE constraint_type IN ('PRIMARY KEY', 'UNIQUE', 'FOREIGN KEY') ORDER BY 1",
            )
            .unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<duckdb::Result<_>>()
            .unwrap()
    }

    const THEATERS: &str = "CREATE TABLE dbo_Adresse_2026 (AdresseID BIGINT, Strasse VARCHAR, OrtID BIGINT); \
        INSERT INTO dbo_Adresse_2026 VALUES (0, '<ohne>', 0), (1, 'Parkanlage 2a', 1); \
        CREATE TABLE Ort (OrtID BIGINT, Ort VARCHAR NOT NULL DEFAULT 'unbekannt'); \
        INSERT INTO Ort VALUES (0, '<ohne Ort>'), (1, 'Donaueschingen'); \
        CREATE TABLE Theater (TheaterID BIGINT, Theater VARCHAR, AdresseID BIGINT); \
        INSERT INTO Theater VALUES (10, 'Union 1', 1), (11, 'Kino', 0);";

    #[test]
    fn suggests_relations_by_column_name_including_export_table_names() {
        let connection = database(THEATERS);
        let catalog = Catalog::read(&connection).unwrap();
        let mut store = RelationStore::default();
        store.dismiss(relation("dbo_Adresse_2026", "OrtID", "Ort", "OrtID"));

        let found = suggestions(&catalog, &store);

        assert_eq!(
            found,
            [relation(
                "Theater",
                "AdresseID",
                "dbo_Adresse_2026",
                "AdresseID"
            )]
        );
    }

    #[test]
    fn suggestions_prefer_tables_from_the_same_source() {
        let connection = database(
            "CREATE TABLE sharc_Adresse (AdresseID INTEGER); CREATE TABLE dcwms_Adresse (AdresseID INTEGER); \
             CREATE TABLE sharc_Theater (TheaterID INTEGER, AdresseID INTEGER); \
             CREATE TABLE Kino (KinoID INTEGER, AdresseID INTEGER);",
        );
        let catalog = Catalog::read(&connection).unwrap();

        let found = suggestions(&catalog, &RelationStore::default());

        assert_eq!(
            found,
            [
                relation("Kino", "AdresseID", "dcwms_Adresse", "AdresseID"),
                relation("Kino", "AdresseID", "sharc_Adresse", "AdresseID"),
                relation("sharc_Theater", "AdresseID", "sharc_Adresse", "AdresseID"),
            ]
        );
    }

    #[test]
    fn applies_keys_and_keeps_rows_and_column_details() {
        let connection = database(THEATERS);
        let relations = [
            relation("Theater", "AdresseID", "dbo_Adresse_2026", "AdresseID"),
            relation("dbo_Adresse_2026", "OrtID", "Ort", "OrtID"),
        ];

        apply_keys(&connection, &relations).unwrap();

        assert_eq!(
            constraints(&connection),
            [
                "Ort PRIMARY KEY OrtID",
                "Theater FOREIGN KEY AdresseID -> dbo_Adresse_2026",
                "dbo_Adresse_2026 FOREIGN KEY OrtID -> Ort",
                "dbo_Adresse_2026 PRIMARY KEY AdresseID",
            ]
        );
        let rows: i64 = connection
            .query_row("SELECT count(*) FROM Theater JOIN dbo_Adresse_2026 USING (AdresseID) JOIN Ort USING (OrtID)", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 2);
        let catalog = Catalog::read(&connection).unwrap();
        let ort = catalog.table("Ort").unwrap().column("Ort").unwrap();
        assert!(!ort.nullable);
        assert_eq!(ort.default.as_deref(), Some("'unbekannt'"));

        apply_keys(&connection, &relations[1..]).unwrap();
        assert_eq!(
            constraints(&connection),
            [
                "Ort PRIMARY KEY OrtID",
                "dbo_Adresse_2026 FOREIGN KEY OrtID -> Ort"
            ]
        );
    }

    #[test]
    fn reports_orphans_duplicates_types_and_cycles_without_a_key() {
        let connection = database(
            "CREATE TABLE Adresse (AdresseID BIGINT, TheaterID BIGINT); INSERT INTO Adresse VALUES (1, 10), (1, 11); \
             CREATE TABLE Theater (TheaterID BIGINT, AdresseID BIGINT, OrtID INTEGER, Kopie BIGINT); \
             INSERT INTO Theater VALUES (10, 1, 1, 99), (11, 2, 1, 98); \
             CREATE TABLE Ort (OrtID BIGINT); INSERT INTO Ort VALUES (1); \
             CREATE TABLE Kopie (KopieID BIGINT, TheaterID BIGINT); INSERT INTO Kopie VALUES (98, 10), (99, 11);",
        );
        let store = RelationStore {
            relations: vec![
                relation("Theater", "AdresseID", "Adresse", "AdresseID"),
                relation("Theater", "OrtID", "Ort", "OrtID"),
                relation("Adresse", "TheaterID", "Theater", "TheaterID"),
                relation("Kopie", "TheaterID", "Theater", "TheaterID"),
                relation("Theater", "Kopie", "Kopie", "KopieID"),
                relation("Kopie", "TheaterID", "Missing", "TheaterID"),
            ],
            dismissed: Vec::new(),
        };

        apply_keys(&connection, &store.relations).unwrap();
        let problems: Vec<Option<String>> = overview(&connection, &store)
            .unwrap()
            .relations
            .into_iter()
            .map(|status| status.problem)
            .collect();

        assert_eq!(
            problems,
            [
                Some("1 value occurs more than once in Adresse.AdresseID, for example 1; a key needs unique values.".into()),
                Some("Theater.OrtID is INTEGER, but Ort.OrtID is BIGINT; a key needs the same type on both sides.".into()),
                None,
                Some("Kopie and Theater point at each other in a circle; DuckDB can't create keys for that.".into()),
                Some("Theater and Kopie point at each other in a circle; DuckDB can't create keys for that.".into()),
                Some("The table Missing doesn't exist.".into()),
            ]
        );
        assert_eq!(
            constraints(&connection),
            [
                "Adresse FOREIGN KEY TheaterID -> Theater",
                "Theater PRIMARY KEY TheaterID"
            ]
        );

        connection
            .execute_batch("INSERT INTO Theater VALUES (12, 1, 1, 97)")
            .unwrap();
        let orphan = relation("Theater", "Kopie", "Kopie", "KopieID");
        let checked =
            check_relations(&connection, &Catalog::read(&connection).unwrap(), &[orphan]).unwrap();
        assert_eq!(
            checked[0],
            Err(
                "Theater has 1 row whose Kopie has no match in Kopie.KopieID, for example 97."
                    .into()
            )
        );
    }
}

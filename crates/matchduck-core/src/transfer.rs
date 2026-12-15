//! The files that carry work between machines: a reference file with the reference sources'
//! tables, their definitions, and the settled differences, and a customer package with one
//! customer's tables, its fill definition, and its decisions so far. Both are DuckDB files
//! (`.matchduck`) with the tables under their names and a JSON manifest in `matchduck_transfer`.
//! Opening a reference file replaces the reference and rebuilds it; opening a package runs the
//! fill. Both compare the stamps with the manifest's and warn where they differ.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use duckdb::{Connection, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::backup::TIME_FORMAT;
use crate::catalog::{Catalog, quote_identifier};
use crate::database::in_transaction;
use crate::decisions_file::{self, Entry, LoadMode, Skipped};
use crate::error::{Error, Result};
use crate::file_import::sanitize_name;
use crate::fill::{self, Assessment, Decided, FillCounts, FillCustomer, FillStore};
use crate::matching::quote_literal;
use crate::reference::{self, NumberCounts, ReferenceOverview, ReferenceStore};
use crate::relations::{self, Relation};
use crate::theater_source::TheaterSource;

const FORMAT: u64 = 1;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const ALIAS: &str = "transfer";
const MANIFEST_TABLE: &str = "matchduck_transfer";
const NAMED_LIKE: &str =
    "Choose a file named like matchduck_reference_2026-12-11.matchduck or TOBIS_package_2026-12-11.matchduck.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    MatchduckReference,
    MatchduckCustomer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRows {
    pub name: String,
    pub rows: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceManifest {
    pub kind: Kind,
    pub format: u64,
    pub app_version: String,
    pub created_at: String,
    /// The content of `reference.json`.
    pub reference: ReferenceStore,
    /// [`fill::reference_stamp`] over every row.
    pub reference_stamp: Option<String>,
    pub numbers: NumberCounts,
    pub tables: Vec<TableRows>,
}

/// The customer's entry of `fill.json`; each decision and assessment also has its theater of the last run.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackedCustomer {
    pub name: String,
    pub source: TheaterSource,
    #[serde(default)]
    pub decisions: BTreeMap<String, Entry<Decided>>,
    #[serde(default)]
    pub assessments: BTreeMap<String, Entry<Assessment>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerManifest {
    pub kind: Kind,
    pub format: u64,
    pub app_version: String,
    pub created_at: String,
    pub customer: PackedCustomer,
    /// Both of the customer's last run.
    pub reference_stamp: Option<String>,
    pub run_stamp: Option<String>,
    pub counts: FillCounts,
    pub tables: Vec<TableRows>,
}

enum Manifest {
    Reference(ReferenceManifest),
    Customer(CustomerManifest),
}

impl Manifest {
    fn tables(&self) -> &[TableRows] {
        match self {
            Manifest::Reference(manifest) => &manifest.tables,
            Manifest::Customer(manifest) => &manifest.tables,
        }
    }

    fn app_version(&self) -> &str {
        match self {
            Manifest::Reference(manifest) => &manifest.app_version,
            Manifest::Customer(manifest) => &manifest.app_version,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exported<M> {
    pub file: PathBuf,
    pub manifest: M,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewTable {
    pub name: String,
    pub rows: u64,
    /// A table of that name exists here and is replaced.
    pub replaces: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplacedReference {
    pub sources: Vec<String>,
    pub assessments: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferPreview {
    pub kind: Kind,
    pub created_at: String,
    pub app_version: String,
    pub tables: Vec<PreviewTable>,
    /// Reference file: what this app has now and loses; None when it has no reference.
    pub replaces_reference: Option<ReplacedReference>,
    /// Reference file: the sources it brings.
    pub sources: Vec<String>,
    pub customer: Option<String>,
    pub counts: Option<FillCounts>,
    /// Decisions and assessments.
    pub decisions_in_file: u64,
    /// Package: the decisions and assessments the customer has here; they are kept.
    pub decisions_here: u64,
    pub warnings: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferResult {
    pub kind: Kind,
    pub warnings: Vec<String>,
    pub reference: Option<ReferenceOverview>,
    /// Reference file: customers whose run is outdated now.
    pub outdated_customers: Vec<String>,
    pub customer: Option<FillCustomer>,
    /// Package: the manifest's decisions and assessments that weren't added.
    pub skipped: Vec<Skipped>,
}

/// What opening a file saves through the session, so that the saves are backed up as everywhere.
pub enum Save<'a> {
    /// A backup of `reference.json` as it is, whatever the age of the newest one.
    ReferenceBackup,
    Reference(&'a ReferenceStore),
    Fill(&'a FillStore),
}

/// `matchduck_reference_<yyyy-mm-dd>.matchduck`.
pub fn reference_file_name(now: DateTime<Utc>) -> String {
    format!("matchduck_reference_{}.matchduck", now.format("%Y-%m-%d"))
}

/// `<customer>_package_<yyyy-mm-dd>.matchduck`.
pub fn package_file_name(customer: &str, now: DateTime<Utc>) -> Result<String> {
    let name = sanitize_name(customer);
    if name.is_empty() {
        return Err(Error::Match(format!(
            "The customer name {customer:?} gives no file name. Give the customer a name with letters or digits."
        )));
    }
    Ok(format!("{name}_package_{}.matchduck", now.format("%Y-%m-%d")))
}

/// Writes the reference file into `directory`, with the reference rebuilt from the tables as they are; refuses an
/// empty reference and a source whose table is missing.
pub fn export_reference(
    connection: &Connection,
    store: ReferenceStore,
    directory: &Path,
    now: DateTime<Utc>,
) -> Result<Exported<ReferenceManifest>> {
    check_directory(directory, "reference file")?;
    if store.sources.is_empty() {
        return Err(Error::Match("There is no reference to export. Add a reference source first.".to_owned()));
    }
    let catalog = Catalog::read(connection)?;
    let mut names = Vec::new();
    for source in &store.sources {
        let missing: Vec<String> = source.tables.iter().flat_map(|table| table.missing_tables(&catalog)).collect();
        if !missing.is_empty() {
            return Err(Error::Match(format!(
                "{} of the reference source {} {}. Import {} again, or remove the source, before you export the \
                 reference.",
                tables_named(&missing),
                source.name,
                if missing.len() == 1 { "doesn't exist" } else { "don't exist" },
                if missing.len() == 1 { "it" } else { "them" },
            )));
        }
        names.extend(source.tables.iter().flat_map(TheaterSource::tables));
    }
    reference::load(connection, &store, None)?;
    let tables = table_rows(connection, &catalog, &names)?;
    let manifest = ReferenceManifest {
        kind: Kind::MatchduckReference,
        format: FORMAT,
        app_version: APP_VERSION.to_owned(),
        created_at: now.format(TIME_FORMAT).to_string(),
        reference_stamp: fill::reference_stamp(connection, "")?,
        numbers: reference::overview(connection, &store)?.numbers,
        reference: store,
        tables,
    };
    let path = directory.join(reference_file_name(now));
    write(connection, &path, &manifest.tables, &manifest)?;
    Ok(Exported { file: path, manifest })
}

/// Writes the customer's package into `directory`; refuses a customer without a current run or with a missing table.
pub fn create_package(
    connection: &Connection,
    store: &FillStore,
    customer: &str,
    directory: &Path,
    now: DateTime<Utc>,
) -> Result<Exported<CustomerManifest>> {
    check_directory(directory, "package")?;
    let index = store.position(customer).ok_or_else(|| fill::no_customer(customer))?;
    let definition = &store.customers[index];
    let name = definition.name.as_str();
    let run = decisions_file::last_run(connection, name)?.ok_or_else(|| {
        Error::Match(format!("There is no fill run for {name}. Run the fill, then create its package."))
    })?;
    if run.run_stamp.is_none() {
        return Err(Error::Match(format!(
            "The last run of {name} is from an older matchduck. Run the fill again, then create its package."
        )));
    }
    let catalog = Catalog::read(connection)?;
    let missing = definition.source.missing_tables(&catalog);
    if !missing.is_empty() {
        return Err(Error::Match(format!(
            "{} of {name} {}. Import {} again and run the fill, then create the package.",
            tables_named(&missing),
            if missing.len() == 1 { "doesn't exist" } else { "don't exist" },
            if missing.len() == 1 { "it" } else { "them" },
        )));
    }
    let summary = fill::customer_summary(connection, definition)?;
    if summary.outdated.is_some() {
        return Err(Error::Match(format!(
            "The reference changed after the last run of {name}. Run the fill again, then create its package."
        )));
    }
    let (decisions, assessments) = decisions_file::entries(connection, definition)?;
    let manifest = CustomerManifest {
        kind: Kind::MatchduckCustomer,
        format: FORMAT,
        app_version: APP_VERSION.to_owned(),
        created_at: now.format(TIME_FORMAT).to_string(),
        customer: PackedCustomer { name: name.to_owned(), source: definition.source.clone(), decisions, assessments },
        reference_stamp: run.reference_stamp,
        run_stamp: run.run_stamp,
        counts: summary.counts,
        tables: table_rows(connection, &catalog, &definition.source.tables())?,
    };
    let path = directory.join(package_file_name(name, now)?);
    write(connection, &path, &manifest.tables, &manifest)?;
    Ok(Exported { file: path, manifest })
}

/// What opening `file` would do; changes nothing.
pub fn inspect(
    connection: &Connection,
    file: &Path,
    references: &ReferenceStore,
    fills: &FillStore,
) -> Result<TransferPreview> {
    check_file(file)?;
    let manifest = attached(connection, file, true, || read_manifest(connection, file))?;
    let catalog = Catalog::read(connection)?;
    let tables = manifest
        .tables()
        .iter()
        .map(|table| PreviewTable {
            name: table.name.clone(),
            rows: table.rows,
            replaces: catalog.table(&table.name).is_some(),
        })
        .collect();
    let mut warnings = version_warning(&manifest);
    Ok(match manifest {
        Manifest::Reference(manifest) => TransferPreview {
            kind: manifest.kind,
            created_at: manifest.created_at,
            app_version: manifest.app_version,
            tables,
            replaces_reference: (!references.sources.is_empty() || !references.assessments.is_empty()).then(|| {
                ReplacedReference {
                    sources: references.sources.iter().map(|source| source.name.clone()).collect(),
                    assessments: references.assessments.len() as u64,
                }
            }),
            sources: manifest.reference.sources.iter().map(|source| source.name.clone()).collect(),
            customer: None,
            counts: None,
            decisions_in_file: 0,
            decisions_here: 0,
            warnings,
        },
        Manifest::Customer(manifest) => {
            let customer = &manifest.customer;
            if references.sources.is_empty() {
                warnings.push("There is no reference here yet. Open the reference file first, then the package.".to_owned());
            } else if fill::reference_stamp(connection, customer.source.main_table())? != manifest.reference_stamp {
                warnings.push(
                    "The reference here isn't the one the package was made with, so the fill here may give other \
                     counts than the package's. Open the reference file that came with the package first."
                        .to_owned(),
                );
            }
            let decisions_here = fills.position(&customer.name).map_or(0, |index| {
                let here = &fills.customers[index];
                (here.decisions.len() + here.assessments.len()) as u64
            });
            TransferPreview {
                kind: manifest.kind,
                created_at: manifest.created_at,
                app_version: manifest.app_version,
                tables,
                replaces_reference: None,
                sources: Vec::new(),
                customer: Some(customer.name.clone()),
                decisions_in_file: (customer.decisions.len() + customer.assessments.len()) as u64,
                decisions_here,
                counts: Some(manifest.counts),
                warnings,
            }
        }
    })
}

/// Opens `file`: copies its tables over the tables of the same name, with the keys off around it,
/// then replaces the reference and rebuilds it, or sets the customer, runs its fill, and adds the
/// package's decisions where there is no local one. A package needs a reference here.
pub fn open(
    connection: &Connection,
    file: &Path,
    references: &ReferenceStore,
    fills: FillStore,
    relations: &[Relation],
    mut save: impl FnMut(Save) -> Result<()>,
) -> Result<TransferResult> {
    check_file(file)?;
    let mut committed = None;
    let detached = attached(connection, file, true, || {
        committed = Some(in_transaction(connection, || {
            let manifest = read_manifest(connection, file)?;
            match &manifest {
                Manifest::Customer(_) if references.sources.is_empty() => {
                    return Err(Error::Match("There is no reference here yet. Open the reference file first.".to_owned()));
                }
                Manifest::Customer(_) => {}
                Manifest::Reference(_) => save(Save::ReferenceBackup)?,
            }
            let warnings = version_warning(&manifest);
            relations::apply_keys_in_transaction(connection, &[])?;
            for table in manifest.tables() {
                connection.execute_batch(&format!(
                    "CREATE OR REPLACE TABLE main.{} AS FROM {}",
                    quote_identifier(&table.name),
                    in_file(&table.name)
                ))?;
            }
            relations::apply_keys_in_transaction(connection, relations)?;
            match manifest {
                Manifest::Reference(manifest) => open_reference(connection, manifest, &fills, save, warnings),
                Manifest::Customer(manifest) => open_package(connection, manifest, fills, save, warnings),
            }
        })?);
        Ok(())
    });
    // Once committed, a detach failure is a cleanup warning, not a failed import.
    match (committed, detached) {
        (Some(mut result), cleanup) => {
            if let Err(error) = cleanup {
                result.warnings.push(format!("Could not detach the imported file: {error}"));
            }
            Ok(result)
        }
        (None, Err(error)) => Err(error),
        (None, Ok(())) => unreachable!("successful import has a result"),
    }
}

fn open_reference(
    connection: &Connection,
    manifest: ReferenceManifest,
    fills: &FillStore,
    mut save: impl FnMut(Save) -> Result<()>,
    mut warnings: Vec<String>,
) -> Result<TransferResult> {
    let store = manifest.reference;
    reference::load_in_transaction(connection, &store, None)?;
    let here = fill::reference_stamp(connection, "")?;
    if here != manifest.reference_stamp {
        warnings.push(format!(
            "The reference built here from the file's tables and definitions differs from the coordinator's (stamp \
             {} here, {} in the file), so this matchduck and the one that made the file differ. Install the \
             coordinator's matchduck, then open the file again.",
            here.as_deref().unwrap_or("none"),
            manifest.reference_stamp.as_deref().unwrap_or("none")
        ));
    }
    if fill::needs_upgrade(connection)? {
        fill::ensure_tables(connection)?;
    }
    let outdated_customers = fill::overview(connection, fills)?
        .into_iter()
        .filter(|customer| customer.outdated.is_some())
        .map(|customer| customer.customer)
        .collect();
    let overview = reference::overview(connection, &store)?;
    save(Save::Reference(&store))?;
    Ok(TransferResult {
        kind: Kind::MatchduckReference,
        warnings,
        reference: Some(overview),
        outdated_customers,
        customer: None,
        skipped: Vec::new(),
    })
}

/// The run comes before the decisions: they are checked against the theaters of the run here.
fn open_package(
    connection: &Connection,
    manifest: CustomerManifest,
    mut fills: FillStore,
    mut save: impl FnMut(Save) -> Result<()>,
    mut warnings: Vec<String>,
) -> Result<TransferResult> {
    let packed = manifest.customer;
    fills.set(&packed.name, packed.source.clone())?;
    let index = fills.position(&packed.name).ok_or_else(|| fill::no_customer(&packed.name))?;
    fill::run_in_transaction(connection, &fills.customers[index])?;
    let applied = decisions_file::apply(
        connection,
        &mut fills.customers[index],
        &packed.decisions,
        &packed.assessments,
        LoadMode::KeepMine,
    )?;
    let definition = &fills.customers[index];
    fill::mirror_decisions_in_transaction(connection, definition)?;
    let summary = fill::customer_summary(connection, definition)?;
    let (reference_stamp, run_stamp) = decisions_file::last_run(connection, &definition.name)?
        .map(|run| (run.reference_stamp, run.run_stamp))
        .unwrap_or_default();
    let counts = side_by_side(&manifest.counts, &summary.counts);
    if reference_stamp != manifest.reference_stamp {
        warnings.push(format!(
            "This run read another reference than the package's run, so the automatic fills may differ. Open the \
             reference file that came with the package, then the package again. {counts}"
        ));
    }
    if run_stamp != manifest.run_stamp {
        warnings.push(format!(
            "This run read other theaters, or judged them otherwise, than the package's run. {counts}"
        ));
    }
    save(Save::Fill(&fills))?;
    Ok(TransferResult {
        kind: Kind::MatchduckCustomer,
        warnings,
        reference: None,
        outdated_customers: Vec::new(),
        customer: Some(summary),
        skipped: applied.skipped,
    })
}

fn side_by_side(package: &FillCounts, here: &FillCounts) -> String {
    let pairs = [
        ("theaters", package.theaters, here.theaters),
        ("with a number", package.has_number, here.has_number),
        ("differs", package.differs, here.differs),
        ("auto", package.auto, here.auto),
        ("review", package.review, here.review),
        ("none", package.none, here.none),
        ("closed", package.closed, here.closed),
    ];
    let pairs: Vec<String> = pairs.iter().map(|(name, package, here)| format!("{name} {package} / {here}")).collect();
    format!("Counts in the package / here: {}.", pairs.join(", "))
}

fn version_warning(manifest: &Manifest) -> Vec<String> {
    let version = manifest.app_version();
    if version == APP_VERSION {
        return Vec::new();
    }
    vec![format!("The file was made by matchduck {version}; this is matchduck {APP_VERSION}.")]
}

fn tables_named(tables: &[String]) -> String {
    match tables {
        [table] => format!("The table {table}"),
        tables => format!("The tables {}", tables.join(", ")),
    }
}

fn check_directory(directory: &Path, what: &str) -> Result<()> {
    if directory.is_dir() {
        return Ok(());
    }
    Err(Error::Match(format!(
        "The folder {} doesn't exist. Choose an existing folder for the {what}.",
        directory.display()
    )))
}

/// Each table once, under its name here, with its rows; the caller checked that they exist.
fn table_rows(connection: &Connection, catalog: &Catalog, names: &[&str]) -> Result<Vec<TableRows>> {
    let mut tables: Vec<TableRows> = Vec::new();
    for table in names.iter().filter_map(|name| catalog.table(name)) {
        if tables.iter().any(|known| known.name.eq_ignore_ascii_case(&table.name)) {
            continue;
        }
        let rows: i64 = connection.query_row(
            &format!("SELECT count(*) FROM main.{}", quote_identifier(&table.name)),
            [],
            |row| row.get(0),
        )?;
        tables.push(TableRows { name: table.name.clone(), rows: reference::count(rows) });
    }
    Ok(tables)
}

fn in_file(table: &str) -> String {
    format!("{ALIAS}.main.{}", quote_identifier(table))
}

/// Writes `<file>.tmp` and renames it to `path` once complete; a failure leaves neither.
fn write(connection: &Connection, path: &Path, tables: &[TableRows], manifest: &impl Serialize) -> Result<()> {
    let temporary = with_suffix(path, ".tmp");
    let remove_leftovers = || {
        fs::remove_file(&temporary).ok();
        fs::remove_file(with_suffix(&temporary, ".wal")).ok();
    };
    remove_leftovers();
    let text = serde_json::to_string_pretty(manifest).map_err(Error::Serialize)?;
    let written = attached(connection, &temporary, false, || {
        for table in tables {
            connection.execute_batch(&format!(
                "CREATE TABLE {} AS FROM main.{}",
                in_file(&table.name),
                quote_identifier(&table.name)
            ))?;
        }
        connection.execute_batch(&format!(
            "CREATE TABLE {table} (key VARCHAR, value VARCHAR); INSERT INTO {table} VALUES ('manifest', {});",
            quote_literal(&text),
            table = in_file(MANIFEST_TABLE)
        ))?;
        Ok(())
    })
    .and_then(|()| fs::rename(&temporary, path).map_err(Error::io(format!("writing {}", path.display()))));
    if written.is_err() {
        remove_leftovers();
    }
    written
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Runs `work` with `file` attached as `transfer` and detaches in every outcome.
fn attached<T>(connection: &Connection, file: &Path, read_only: bool, work: impl FnOnce() -> Result<T>) -> Result<T> {
    let options = if read_only { "READ_ONLY" } else { "STORAGE_VERSION 'v1.4.0'" };
    connection
        .execute_batch(&format!(
            "DETACH DATABASE IF EXISTS {ALIAS}; ATTACH {} AS {ALIAS} ({options});",
            quote_literal(&file.to_string_lossy())
        ))
        .map_err(|error| match read_only {
            true => damaged(file, &error.to_string()),
            false => Error::Match(format!(
                "matchduck couldn't create {} ({error}). Choose a folder that matchduck may write to.",
                file.display()
            )),
        })?;
    let result = work();
    let detached = connection.execute_batch(&format!("DETACH {ALIAS}"));
    let value = result?;
    detached?;
    Ok(value)
}

fn damaged(file: &Path, detail: &str) -> Error {
    Error::Match(format!("{} is a damaged matchduck file ({detail}). Ask for the file again.", file.display()))
}

/// Refuses a file that isn't a DuckDB database before DuckDB tries to read it as anything else.
fn check_file(file: &Path) -> Result<()> {
    let mut header = [0u8; 12];
    let read = fs::File::open(file)
        .and_then(|mut opened| opened.read(&mut header))
        .map_err(Error::io(format!("reading {}", file.display())))?;
    if read == header.len() && &header[8..12] == b"DUCK" {
        return Ok(());
    }
    if decisions_file::read(file).is_ok() {
        return Err(Error::Match(format!(
            "{} is a decisions file. Load it with Load decisions on the customer's fill page.",
            file.display()
        )));
    }
    Err(Error::Match(format!(
        "{} isn't a reference file or a customer package of matchduck. {NAMED_LIKE}",
        file.display()
    )))
}

/// Reads the manifest of the attached file and checks that its tables are there.
fn read_manifest(connection: &Connection, file: &Path) -> Result<Manifest> {
    let in_transfer = |table: &str| -> Result<bool> {
        let found: i64 = connection.query_row(
            "SELECT count(*) FROM duckdb_tables() WHERE database_name = ? AND schema_name = 'main' AND table_name = ?",
            params![ALIAS, table],
            |row| row.get(0),
        )?;
        Ok(found > 0)
    };
    if !in_transfer(MANIFEST_TABLE)? {
        return Err(Error::Match(format!(
            "{} is a DuckDB database, but not a reference file or a customer package of matchduck. {NAMED_LIKE}",
            file.display()
        )));
    }
    let text: Option<String> = connection.query_row(
        &format!("SELECT max(value) FROM {} WHERE key = 'manifest'", in_file(MANIFEST_TABLE)),
        [],
        |row| row.get(0),
    )?;
    let value: Value = text
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or_else(|| damaged(file, "its manifest is missing"))?;
    let kind = value.get("kind").and_then(Value::as_str).unwrap_or_default().to_owned();
    if kind != "matchduckReference" && kind != "matchduckCustomer" {
        return Err(Error::Match(format!(
            "{} is a matchduck file of the kind {kind:?}, which this matchduck doesn't know. Install the matchduck \
             that made it, then open the file again.",
            file.display()
        )));
    }
    let format = value.get("format").and_then(Value::as_u64).unwrap_or_default();
    if format > FORMAT {
        return Err(Error::Match(format!(
            "{} has format {format}, which this matchduck doesn't know. Install the matchduck that made it, then \
             open the file again.",
            file.display()
        )));
    }
    let manifest = if kind == "matchduckReference" {
        Manifest::Reference(parse(file, value)?)
    } else {
        Manifest::Customer(parse(file, value)?)
    };
    for table in manifest.tables() {
        if table.name.to_lowercase().starts_with("matchduck_") || !in_transfer(&table.name)? {
            return Err(damaged(file, &format!("the table {} is missing", table.name)));
        }
        let count: i64 = connection.query_row(
            &format!("SELECT count(*) FROM {}", in_file(&table.name)),
            [],
            |row| row.get(0),
        )?;
        if reference::count(count) != table.rows {
            return Err(damaged(file, &format!(
                "{} has {count} rows, expected {}", table.name, table.rows
            )));
        }
    }
    Ok(manifest)
}

fn parse<T: DeserializeOwned>(file: &Path, value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|error| damaged(file, &error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    use crate::api::Session;
    use crate::fill::tests::{TABLES, sharc, tobis_source};
    use crate::reference::ReferenceSource;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 11, 14, 32, 5).unwrap()
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("matchduck-transfer-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn session(dir: &Path) -> Session {
        fs::create_dir_all(dir).unwrap();
        Session::open(dir.to_path_buf()).unwrap().with_clock(now)
    }

    /// A session whose database holds the tables of the fill tests.
    fn seeded(dir: &Path) -> Session {
        fs::create_dir_all(dir).unwrap();
        Connection::open(dir.join("matchduck.duckdb")).unwrap().execute_batch(TABLES).unwrap();
        session(dir)
    }

    fn call(session: &Session, command: &str, args: Value) -> Value {
        session.handle(command, args).unwrap()
    }

    fn refused(session: &Session, command: &str, args: Value) -> String {
        session.handle(command, args).unwrap_err().to_string()
    }

    fn texts(session: &Session, sql: &str) -> Vec<String> {
        let rows = session.query(sql).unwrap().rows;
        rows.iter().map(|row| row[0].as_str().map_or_else(|| row[0].to_string(), str::to_owned)).collect()
    }

    /// The coordinator: the SHARC reference and a run for TOBIS.
    fn coordinator(dir: &Path) -> Session {
        let session = seeded(dir);
        call(&session, "setReferenceSource", json!({ "source": sharc() }));
        call(&session, "runFill", json!({ "customer": "TOBIS", "source": tobis_source() }));
        session
    }

    fn decide(session: &Session, theater_id: &str, decision: Value) {
        call(session, "decideFill", json!({ "customer": "TOBIS", "theaterId": theater_id, "decision": decision }));
    }

    /// Exports the reference file and the TOBIS package into `out`.
    fn files(session: &Session, out: &Path) -> (PathBuf, Value) {
        fs::create_dir_all(out).unwrap();
        let reference = call(session, "exportReference", json!({ "directory": out }));
        let package = call(session, "createPackage", json!({ "customer": "tobis", "directory": out }));
        (PathBuf::from(reference["file"].as_str().unwrap()), package)
    }

    fn file(exported: &Value) -> PathBuf {
        PathBuf::from(exported["file"].as_str().unwrap())
    }

    const REFERENCE_ROWS: &str = "SELECT source || ' ' || source_id || ' ' || ffa_nr FROM matchduck_reference ORDER BY 1";

    #[test]
    fn a_reference_file_gives_an_empty_data_folder_the_same_reference_tables_and_stamp() {
        let dir = scratch("reference");
        let a = coordinator(&dir.join("a"));
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();

        let exported = call(&a, "exportReference", json!({ "directory": out }));

        let path = file(&exported);
        assert_eq!(path, out.join("matchduck_reference_2026-12-11.matchduck"));
        assert_eq!(names(&out), ["matchduck_reference_2026-12-11.matchduck"]);
        let manifest = &exported["manifest"];
        assert_eq!(
            [&manifest["kind"], &manifest["format"], &manifest["appVersion"], &manifest["createdAt"]],
            [&json!("matchduckReference"), &json!(1), &json!(APP_VERSION), &json!("2026-12-11T14:32:05Z")]
        );
        assert_eq!(manifest["tables"], json!([{ "name": "sharc_kino", "rows": 12 }]));
        assert_eq!(manifest["numbers"], call(&a, "referenceOverview", json!({}))["numbers"]);
        assert!(manifest["referenceStamp"].as_str().unwrap().starts_with("12:"), "{manifest}");

        let b = session(&dir.join("b"));
        let preview = call(&b, "inspectTransferFile", json!({ "file": path }));
        assert_eq!(preview["tables"], json!([{ "name": "sharc_kino", "rows": 12, "replaces": false }]));
        assert_eq!(
            [&preview["replacesReference"], &preview["sources"], &preview["customer"], &preview["warnings"]],
            [&json!(null), &json!(["SHARC"]), &json!(null), &json!([])]
        );
        assert!(b.list_tables().unwrap().is_empty());

        let opened = call(&b, "openTransferFile", json!({ "file": path }));

        assert_eq!(
            [&opened["kind"], &opened["warnings"], &opened["outdatedCustomers"], &opened["customer"]],
            [&json!("matchduckReference"), &json!([]), &json!([]), &json!(null)]
        );
        assert_eq!(opened["reference"]["numbers"], manifest["numbers"]);
        assert_eq!(
            fs::read_to_string(dir.join("b/reference.json")).unwrap(),
            fs::read_to_string(dir.join("a/reference.json")).unwrap()
        );
        assert_eq!(texts(&b, REFERENCE_ROWS), texts(&a, REFERENCE_ROWS));
        assert_eq!(texts(&b, REFERENCE_ROWS).len(), 12);
        let types = "SELECT table_name || '.' || column_name || ' ' || data_type FROM duckdb_columns() \
                     WHERE table_name = 'sharc_kino' ORDER BY column_index";
        assert_eq!(texts(&b, types), texts(&a, types));
        assert_eq!(texts(&b, types)[0], "sharc_kino.Kino ID INTEGER");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn exporting_rebuilds_the_reference_from_tables_that_changed_since() {
        let dir = scratch("stale");
        let a = coordinator(&dir.join("a"));
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        a.query("INSERT INTO sharc_kino VALUES (13, 'Lux', 'Am Markt 3', 'Bonn', '1004')").unwrap();

        let exported = call(&a, "exportReference", json!({ "directory": out }));

        assert!(exported["manifest"]["referenceStamp"].as_str().unwrap().starts_with("13:"), "{exported}");
        assert_eq!(texts(&a, REFERENCE_ROWS).len(), 13);
        let b = session(&dir.join("b"));
        let opened = call(&b, "openTransferFile", json!({ "file": file(&exported) }));
        assert_eq!(opened["warnings"], json!([]));
        assert_eq!(texts(&b, REFERENCE_ROWS), texts(&a, REFERENCE_ROWS));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_settled_difference_travels_with_the_reference_file() {
        let dir = scratch("settled");
        let a = coordinator(&dir.join("a"));
        let overview = call(&a, "referenceOverview", json!({}));
        let issue = overview["issues"].as_array().unwrap().iter().find(|issue| !issue["b"].is_null()).unwrap();
        let key = issue["key"].as_str().unwrap();
        call(&a, "assessReferenceIssue", json!({ "key": key, "assessment": { "verdict": "aRight" } }));
        let ignored = "SELECT source_id || ' ' || ffa_nr || ' ' || name FROM matchduck_reference_ignored ORDER BY 1";
        assert_eq!(texts(&a, ignored).len(), 1);
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        let path = file(&call(&a, "exportReference", json!({ "directory": out })));

        let b = session(&dir.join("b"));
        let opened = call(&b, "openTransferFile", json!({ "file": path }));

        assert_eq!(opened["warnings"], json!([]));
        assert_eq!(texts(&b, ignored), texts(&a, ignored));
        let settled = opened["reference"]["issues"].as_array().unwrap().iter().find(|found| found["key"] == key).unwrap();
        assert_eq!(settled["settled"], json!(true));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_reference_file_replaces_the_reference_here_and_backs_up_the_old_one_whatever_its_age() {
        let dir = scratch("replace");
        let a = coordinator(&dir.join("a"));
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        let path = file(&call(&a, "exportReference", json!({ "directory": out })));
        let b = seeded(&dir.join("b"));
        let tobis = |name: &str| ReferenceSource { name: name.into(), tables: vec![tobis_source()] };
        call(&b, "setReferenceSource", json!({ "source": tobis("TOBIS") }));
        call(&b, "setReferenceSource", json!({ "source": tobis("VS") }));
        call(&b, "runFill", json!({ "customer": "Kinos", "source": sharc().tables[0] }));
        let old = fs::read_to_string(dir.join("b/reference.json")).unwrap();
        let backup = dir.join("b/backups/reference_2026-12-11_143205.json");
        assert_ne!(fs::read_to_string(&backup).unwrap(), old, "the second save wasn't due for a backup");

        let preview = call(&b, "inspectTransferFile", json!({ "file": path }));
        assert_eq!(preview["replacesReference"], json!({ "sources": ["TOBIS", "VS"], "assessments": 0 }));
        assert_eq!(preview["tables"][0]["replaces"], json!(true));
        let opened = call(&b, "openTransferFile", json!({ "file": path }));

        assert_eq!(fs::read_to_string(&backup).unwrap(), old);
        assert_eq!(
            fs::read_to_string(dir.join("b/reference.json")).unwrap(),
            fs::read_to_string(dir.join("a/reference.json")).unwrap()
        );
        assert_eq!(texts(&b, "SELECT DISTINCT source FROM matchduck_reference"), ["SHARC"]);
        assert_eq!(opened["outdatedCustomers"], json!(["Kinos"]));
        assert_eq!(texts(&b, "SELECT count(*) FROM tobis_Theater"), ["15"]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_package_opened_after_the_reference_gives_the_same_run_and_the_details_of_the_candidates() {
        let dir = scratch("package");
        let a = coordinator(&dir.join("a"));
        decide(&a, "103", json!({ "kind": "accept", "ffaNr": 2002 }));
        let (reference, package) = files(&a, &dir.join("out"));
        let path = file(&package);
        assert_eq!(path, dir.join("out/TOBIS_package_2026-12-11.matchduck"));
        let manifest = &package["manifest"];
        assert_eq!(
            manifest["tables"],
            json!([
                { "name": "tobis_Theater", "rows": 15 },
                { "name": "tobis_Adresse", "rows": 12 },
                { "name": "tobis_Ort", "rows": 11 },
            ])
        );
        let here = call(&a, "fillOverview", json!(null));
        assert_eq!(manifest["runStamp"], here[0]["runStamp"]);
        assert_eq!(manifest["counts"], here[0]["counts"]);
        assert_eq!(
            [&manifest["customer"]["name"], &manifest["customer"]["decisions"]["103"]["theater"]["name"]],
            [&json!("TOBIS"), &json!("Atelier")]
        );
        let b = session(&dir.join("b"));
        call(&b, "openTransferFile", json!({ "file": reference }));

        let preview = call(&b, "inspectTransferFile", json!({ "file": path }));
        assert_eq!(
            [&preview["kind"], &preview["customer"], &preview["decisionsInFile"], &preview["decisionsHere"]],
            [&json!("matchduckCustomer"), &json!("TOBIS"), &json!(1), &json!(0)]
        );
        assert_eq!([&preview["counts"], &preview["warnings"]], [&manifest["counts"], &json!([])]);
        assert_eq!(preview["tables"][0], json!({ "name": "tobis_Theater", "rows": 15, "replaces": false }));
        let opened = call(&b, "openTransferFile", json!({ "file": path }));

        assert_eq!([&opened["warnings"], &opened["skipped"]], [&json!([]), &json!([])]);
        let customer = &opened["customer"];
        assert_eq!([&customer["runStamp"], &customer["counts"]], [&manifest["runStamp"], &manifest["counts"]]);
        assert_eq!(customer["counts"]["accepted"], json!(1));
        let review = call(&b, "fillRows", json!({ "customer": "TOBIS", "status": "review" }));
        let theater_id = review[0]["theaterId"].as_str().unwrap();
        let details = call(&b, "fillDetails", json!({ "customer": "TOBIS", "theaterId": theater_id }));
        let rows = &details["candidates"][0]["sourceRows"];
        assert_eq!([&rows["table"], &rows["problem"]], [&json!("sharc_kino"), &json!(null)]);
        assert_eq!(rows["total"], json!(1));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn incomplete_package_is_refused_before_replacing_a_table() {
        let dir = scratch("missing-rows");
        let a = coordinator(&dir.join("a"));
        let (_, package) = files(&a, &dir.join("out"));
        let path = file(&package);
        Connection::open(&path).unwrap().execute_batch("DELETE FROM tobis_Theater").unwrap();
        let error = a.open_transfer_file(&path).err().unwrap();
        assert!(error.to_string().contains("0 rows, expected 15"), "{error}");
        assert_eq!(texts(&a, "SELECT count(*) FROM tobis_Theater"), ["15"]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn failed_package_save_restores_source_tables_and_removes_the_new_run() {
        let dir = scratch("package-rollback");
        let a = coordinator(&dir.join("a"));
        let (reference, package) = files(&a, &dir.join("out"));
        let b = session(&dir.join("b"));
        b.open_transfer_file(&reference).unwrap();
        b.query("CREATE TABLE tobis_Theater AS SELECT 'old' AS marker").unwrap();
        fs::create_dir(dir.join("b/fill.json.tmp")).unwrap();
        let failure = b.open_transfer_file(&file(&package)).err().unwrap();
        assert!(failure.to_string().contains("fill.json"), "{failure}");
        assert_eq!(texts(&b, "SELECT marker FROM tobis_Theater"), ["old"]);
        assert_eq!(texts(&b, "SELECT count(*) FROM duckdb_tables() WHERE table_name IN ('tobis_Adresse', 'matchduck_fill_runs')"), ["0"]);
        assert!(!dir.join("b/fill.json").exists());
        fs::remove_dir(dir.join("b/fill.json.tmp")).unwrap();
        b.open_transfer_file(&file(&package)).unwrap();
        assert_eq!(texts(&b, "SELECT count(*) FROM tobis_Theater"), ["15"]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_package_before_any_reference_is_refused_and_copies_nothing() {
        let dir = scratch("no-reference");
        let a = coordinator(&dir.join("a"));
        let (_, package) = files(&a, &dir.join("out"));
        let b = session(&dir.join("b"));

        let preview = call(&b, "inspectTransferFile", json!({ "file": file(&package) }));
        let error = refused(&b, "openTransferFile", json!({ "file": file(&package) }));

        assert_eq!(preview["warnings"], json!(["There is no reference here yet. Open the reference file first, then the package."]));
        assert_eq!(error, "There is no reference here yet. Open the reference file first.");
        assert!(b.list_tables().unwrap().is_empty());
        assert!(!dir.join("b/fill.json").exists());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_package_keeps_the_decisions_here_and_adds_its_own_where_there_is_none() {
        let dir = scratch("keep-mine");
        let a = coordinator(&dir.join("a"));
        decide(&a, "103", json!({ "kind": "accept", "ffaNr": 2002 }));
        decide(&a, "104", json!({ "kind": "reject" }));
        decide(&a, "105", json!({ "kind": "accept", "ffaNr": 3002 }));
        let (reference, package) = files(&a, &dir.join("out"));
        let b = session(&dir.join("b"));
        call(&b, "openTransferFile", json!({ "file": reference }));
        call(&b, "openTransferFile", json!({ "file": file(&package) }));
        decide(&b, "103", json!({ "kind": "reject" }));
        decide(&b, "104", json!({ "kind": "clear" }));

        let preview = call(&b, "inspectTransferFile", json!({ "file": file(&package) }));
        let opened = call(&b, "openTransferFile", json!({ "file": file(&package) }));

        assert_eq!([&preview["decisionsInFile"], &preview["decisionsHere"]], [&json!(3), &json!(2)]);
        assert_eq!(opened["skipped"], json!([]));
        let saved: Value = serde_json::from_str(&fs::read_to_string(dir.join("b/fill.json")).unwrap()).unwrap();
        let decisions = &saved["customers"][0]["decisions"];
        assert_eq!(
            [&decisions["103"]["kind"], &decisions["104"]["kind"], &decisions["105"]["ffaNr"]],
            [&json!("reject"), &json!("reject"), &json!(3002)]
        );
        assert_eq!(
            texts(&b, "SELECT theater_id || ' ' || ffa_nr || ' ' || origin FROM matchduck_fill_result WHERE theater_id IN ('103', '105')"),
            ["105 3002 manual"]
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_package_against_another_reference_warns_with_the_counts_of_both_runs() {
        let dir = scratch("other-reference");
        let a = coordinator(&dir.join("a"));
        let (reference, package) = files(&a, &dir.join("out"));
        let b = session(&dir.join("b"));
        call(&b, "openTransferFile", json!({ "file": reference }));
        b.query("INSERT INTO sharc_kino VALUES (13, 'Lux', 'Am Markt 3', 'Bonn', '1004')").unwrap();
        call(&b, "rebuildReference", json!({}));

        let opened = call(&b, "openTransferFile", json!({ "file": file(&package) }));

        let counts = "Counts in the package / here: theaters 15 / 15, with a number 2 / 2, differs 2 / 2, auto 2 / 1, \
                      review 7 / 8, none 2 / 2, closed 0 / 0.";
        assert_eq!(
            opened["warnings"],
            json!([
                format!(
                    "This run read another reference than the package's run, so the automatic fills may differ. Open \
                     the reference file that came with the package, then the package again. {counts}"
                ),
                format!("This run read other theaters, or judged them otherwise, than the package's run. {counts}"),
            ])
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_table_that_a_foreign_key_points_to_is_replaced_and_the_key_comes_back() {
        let dir = scratch("keys");
        let a = coordinator(&dir.join("a"));
        let (reference, package) = files(&a, &dir.join("out"));
        let b = seeded(&dir.join("b"));
        call(&b, "setShareDatabase", json!({ "share": false }));
        let relation = json!({ "table": "tobis_Theater", "column": "AdresseID", "refTable": "tobis_Adresse", "refColumn": "AdresseID" });
        call(&b, "addRelation", json!({ "relation": relation }));
        assert_eq!(call(&b, "listRelations", json!({}))["relations"][0]["hasKey"], json!(true));
        b.query("UPDATE tobis_Adresse SET Strasse = 'Holtenauer Straße 162' WHERE AdresseID = 11").unwrap();
        call(&b, "openTransferFile", json!({ "file": reference }));

        let opened = call(&b, "openTransferFile", json!({ "file": file(&package) }));

        assert_eq!(opened["warnings"], json!([]));
        assert_eq!(texts(&b, "SELECT Strasse FROM tobis_Adresse WHERE AdresseID = 11"), ["Holtenauer Str. 162"]);
        let relations = call(&b, "listRelations", json!({}));
        assert_eq!([&relations["relations"][0]["hasKey"], &relations["relations"][0]["problem"]], [&json!(true), &json!(null)]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn exporting_refuses_a_missing_table_and_a_package_refuses_a_missing_or_outdated_run() {
        let dir = scratch("export-refused");
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        let a = seeded(&dir.join("a"));
        let directory = json!({ "directory": out });
        let package = json!({ "customer": "TOBIS", "directory": out });
        assert_eq!(
            refused(&a, "exportReference", directory.clone()),
            "There is no reference to export. Add a reference source first."
        );
        call(&a, "setReferenceSource", json!({ "source": sharc() }));
        let fill = json!({ "customers": [{ "name": "TOBIS", "source": tobis_source() }] });
        fs::write(dir.join("a/fill.json"), fill.to_string()).unwrap();
        assert_eq!(
            refused(&a, "createPackage", package.clone()),
            "There is no fill run for TOBIS. Run the fill, then create its package."
        );
        call(&a, "runFill", json!({ "customer": "TOBIS", "source": tobis_source() }));
        a.query("INSERT INTO sharc_kino VALUES (13, 'Lux', 'Am Markt 3', 'Bonn', '1004')").unwrap();
        call(&a, "rebuildReference", json!({}));
        assert_eq!(
            refused(&a, "createPackage", package.clone()),
            "The reference changed after the last run of TOBIS. Run the fill again, then create its package."
        );
        call(&a, "deleteTable", json!({ "table": "tobis_Ort" }));
        assert_eq!(
            refused(&a, "createPackage", package),
            "The table tobis_Ort of TOBIS doesn't exist. Import it again and run the fill, then create the package."
        );
        call(&a, "deleteTable", json!({ "table": "sharc_kino" }));
        assert_eq!(
            refused(&a, "exportReference", directory),
            "The table sharc_kino of the reference source SHARC doesn't exist. Import it again, or remove the \
             source, before you export the reference."
        );
        assert!(names(&out).is_empty());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_failing_copy_leaves_no_temporary_file_and_no_attached_database() {
        let dir = scratch("failing");
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch("CREATE TABLE kept AS SELECT 1 AS id").unwrap();
        let path = dir.join("broken.matchduck");
        let tables = [TableRows { name: "kept".into(), rows: 1 }, TableRows { name: "gone".into(), rows: 1 }];
        let manifest = json!({ "kind": "matchduckReference", "format": 1 });

        let error = write(&connection, &path, &tables, &manifest).unwrap_err().to_string();

        assert!(error.contains("gone"), "{error}");
        assert!(names(&dir).is_empty(), "{:?}", names(&dir));
        let attached: i64 = connection
            .query_row("SELECT count(*) FROM duckdb_databases() WHERE database_name = 'transfer'", [], |row| row.get(0))
            .unwrap();
        assert_eq!(attached, 0);
        write(&connection, &path, &tables[..1], &manifest).unwrap();
        assert_eq!(names(&dir), ["broken.matchduck"]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_plain_duckdb_file_a_newer_format_an_unknown_kind_and_other_files_are_refused() {
        let dir = scratch("refused");
        let connection = Connection::open_in_memory().unwrap();
        let plain = dir.join("plain.duckdb");
        Connection::open(&plain).unwrap().execute_batch("CREATE TABLE t AS SELECT 1 AS id").unwrap();
        let newer = dir.join("newer.matchduck");
        write(&connection, &newer, &[], &json!({ "kind": "matchduckReference", "format": 2 })).unwrap();
        let unknown = dir.join("unknown.matchduck");
        write(&connection, &unknown, &[], &json!({ "kind": "matchduckWorkspace", "format": 1 })).unwrap();
        let text = dir.join("notes.txt");
        fs::write(&text, "not a database at all").unwrap();
        let decisions = dir.join("TOBIS_decisions_2026-12-11.json");
        let file = json!({ "kind": "matchduckDecisions", "format": 1, "appVersion": APP_VERSION, "savedAt": "",
                           "customer": "TOBIS", "source": tobis_source(), "ranAt": "", "referenceStamp": null,
                           "runStamp": null });
        fs::write(&decisions, file.to_string()).unwrap();
        let error = |path: &Path| {
            inspect(&connection, path, &ReferenceStore::default(), &FillStore::default()).err().unwrap().to_string()
        };

        assert_eq!(
            error(&plain),
            format!(
                "{} is a DuckDB database, but not a reference file or a customer package of matchduck. {NAMED_LIKE}",
                plain.display()
            )
        );
        assert_eq!(
            error(&newer),
            format!(
                "{} has format 2, which this matchduck doesn't know. Install the matchduck that made it, then open \
                 the file again.",
                newer.display()
            )
        );
        assert_eq!(
            error(&unknown),
            format!(
                "{} is a matchduck file of the kind \"matchduckWorkspace\", which this matchduck doesn't know. Install \
                 the matchduck that made it, then open the file again.",
                unknown.display()
            )
        );
        assert_eq!(
            error(&text),
            format!("{} isn't a reference file or a customer package of matchduck. {NAMED_LIKE}", text.display())
        );
        assert_eq!(
            error(&decisions),
            format!("{} is a decisions file. Load it with Load decisions on the customer's fill page.", decisions.display())
        );
        let opened = open(&connection, &newer, &ReferenceStore::default(), FillStore::default(), &[], |_| Ok(()));
        assert!(opened.err().unwrap().to_string().contains("has format 2"));
        let attached: i64 = connection
            .query_row("SELECT count(*) FROM duckdb_databases() WHERE database_name = 'transfer'", [], |row| row.get(0))
            .unwrap();
        assert_eq!(attached, 0);
        fs::remove_dir_all(dir).ok();
    }
}

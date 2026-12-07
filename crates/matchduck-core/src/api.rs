//! The one command surface of the app. The Tauri shell and the dev server both
//! forward `(command, JSON args)` here, so the UI talks to the same code either way.

use std::fs;
use std::path::{Path, PathBuf};

use duckdb::Connection;
use duckdb::types::Value as DuckValue;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::{Catalog, quote_identifier};
use crate::database::{self, Access, Database};
use crate::error::{Error, Result};
use crate::file_import::{self, ImportOutcome, ImportPlan};
use crate::json_file;
use crate::matching::{self, MatchSpec};
use crate::matrix::{self, CustomerSource, CustomerSummary, MatrixOverview};
use crate::relations::{self, Relation, RelationStore, RelationsOverview};
use crate::result_json;
use crate::settings::Settings;
use crate::tables::{self, TableInfo};

/// Larger results are cut off, so one careless `SELECT *` can't flood the webview or the MCP client.
pub const ROW_LIMIT: usize = 1000;
const MCP_TOKEN_FILE: &str = "mcp-token";
const DATABASE_FILE: &str = "matchduck.duckdb";
const SETTINGS_FILE: &str = "settings.json";
const RELATIONS_FILE: &str = "relations.json";

pub struct Session {
    database: Database,
    data_dir: PathBuf,
    mcp_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    duckdb_version: String,
    data_dir: PathBuf,
    database_file: PathBuf,
    share_database: bool,
    /// Where the host serves the MCP endpoint; None when it serves none.
    mcp_url: Option<String>,
    mcp_token: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    /// True when the result had more than [`ROW_LIMIT`] rows.
    pub truncated: bool,
}

#[derive(Deserialize)]
struct QueryArgs {
    sql: String,
}

#[derive(Deserialize)]
struct ImportArgs {
    paths: Vec<PathBuf>,
    prefix: String,
}

#[derive(Deserialize)]
struct PlanArgs {
    paths: Vec<PathBuf>,
    /// None asks for the suggested prefix.
    prefix: Option<String>,
}

#[derive(Deserialize)]
struct ShareArgs {
    share: bool,
}

#[derive(Deserialize)]
struct MatchArgs {
    spec: MatchSpec,
}

#[derive(Deserialize)]
struct CustomerArgs {
    source: CustomerSource,
}

#[derive(Deserialize)]
struct CustomerNameArgs {
    customer: String,
}

#[derive(Deserialize)]
struct SaveArgs {
    name: String,
    sql: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MatchSql {
    sql: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedTable {
    table: String,
}

#[derive(Deserialize)]
struct TableArgs {
    table: String,
}

#[derive(Deserialize)]
struct RelationArgs {
    relation: Relation,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub outcomes: Vec<ImportOutcome>,
    /// Set when the files were imported but the foreign keys couldn't be put back.
    pub keys_error: Option<String>,
}

impl Session {
    pub fn open(data_dir: PathBuf) -> Result<Session> {
        fs::create_dir_all(&data_dir)
            .map_err(Error::io(format!("creating {}", data_dir.display())))?;
        let settings: Settings = json_file::load(&data_dir.join(SETTINGS_FILE))?;
        // Opened with the first command, so a lock held by another tool doesn't stop the app from starting.
        let database = Database::new(data_dir.join(DATABASE_FILE), settings.share_database);
        Ok(Session {
            database,
            data_dir,
            mcp_url: None,
        })
    }

    /// Records where the host serves the MCP endpoint and makes sure a token exists for it.
    pub fn with_mcp_url(mut self, url: String) -> Result<Session> {
        self.mcp_token()?;
        self.mcp_url = Some(url);
        Ok(self)
    }

    /// The bearer token the MCP endpoint requires, generated and saved on first use.
    pub fn mcp_token(&self) -> Result<String> {
        let path = self.data_dir.join(MCP_TOKEN_FILE);
        match fs::read_to_string(&path) {
            Ok(token) if !token.trim().is_empty() => Ok(token.trim().to_owned()),
            Ok(_) => save_new_token(&path),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => save_new_token(&path),
            Err(error) => Err(Error::io(format!("reading {}", path.display()))(error)),
        }
    }

    pub fn handle(&self, command: &str, args: Value) -> Result<Value> {
        match command {
            "status" => to_json(self.status()?),
            "query" => {
                let args: QueryArgs = parse(command, args)?;
                to_json(self.query(&args.sql)?)
            }
            "listTables" => to_json(self.list_tables()?),
            "planImport" => {
                let args: PlanArgs = parse(command, args)?;
                to_json(self.plan_import(&args.paths, args.prefix)?)
            }
            "importFiles" => {
                let args: ImportArgs = parse(command, args)?;
                to_json(self.import_files(&args.paths, &args.prefix)?)
            }
            "matchSql" => {
                let args: MatchArgs = parse(command, args)?;
                to_json(MatchSql {
                    sql: self.match_sql(&args.spec)?,
                })
            }
            "saveAsTable" => {
                let args: SaveArgs = parse(command, args)?;
                to_json(SavedTable {
                    table: self.save_as_table(&args.name, &args.sql)?,
                })
            }
            "matrixOverview" => to_json(self.matrix_overview()?),
            "addToMatrix" => {
                let args: CustomerArgs = parse(command, args)?;
                to_json(self.add_to_matrix(&args.source)?)
            }
            "removeFromMatrix" => {
                let args: CustomerNameArgs = parse(command, args)?;
                self.database.with_connection(Access::Write, |connection| {
                    matrix::remove_customer(connection, &args.customer)
                })?;
                to_json(self.matrix_overview()?)
            }
            "deleteTable" => {
                let args: TableArgs = parse(command, args)?;
                self.delete_table(&args.table)?;
                Ok(Value::Null)
            }
            "listRelations" => to_json(self.list_relations()?),
            "addRelation" => {
                let args: RelationArgs = parse(command, args)?;
                to_json(self.change_relations(|store| store.add(args.relation))?)
            }
            "removeRelation" => {
                let args: RelationArgs = parse(command, args)?;
                to_json(self.change_relations(|store| store.remove(&args.relation))?)
            }
            "dismissSuggestion" => {
                let args: RelationArgs = parse(command, args)?;
                let path = self.data_dir.join(RELATIONS_FILE);
                let mut store: RelationStore = json_file::load(&path)?;
                store.dismiss(args.relation);
                json_file::save(&path, &store)?;
                to_json(self.list_relations()?)
            }
            "applyKeys" => to_json(self.change_relations(|_| {})?),
            "setShareDatabase" => {
                let args: ShareArgs = parse(command, args)?;
                self.set_share_database(args.share)?;
                to_json(self.status()?)
            }
            unknown => Err(Error::UnknownCommand(unknown.to_owned())),
        }
    }

    /// While the file is shared, a query first runs read-only, so it works next to other
    /// readers; DuckDB rejects a write before running it, and then it runs read-write.
    pub fn query(&self, sql: &str) -> Result<QueryResult> {
        match self
            .database
            .with_connection(Access::Read, |connection| run_query(connection, sql))
        {
            Err(error) if database::is_read_only_rejection(&error) => self
                .database
                .with_connection(Access::Write, |connection| run_query(connection, sql)),
            result => result,
        }
    }

    pub fn list_tables(&self) -> Result<Vec<TableInfo>> {
        self.database
            .with_connection(Access::Read, tables::list_tables)
    }

    /// DuckDB can't replace a table that a foreign key points to, so the keys come off
    /// before the import and go back on afterwards.
    pub fn import_files(&self, paths: &[PathBuf], prefix: &str) -> Result<ImportResult> {
        let store: RelationStore = json_file::load(&self.data_dir.join(RELATIONS_FILE))?;
        let settings_file = self.data_dir.join(SETTINGS_FILE);
        let mut settings: Settings = json_file::load(&settings_file)?;
        settings.last_source_prefix = prefix.to_owned();
        json_file::save(&settings_file, &settings)?;
        self.database.with_connection(Access::Write, |connection| {
            relations::apply_keys(connection, &[])?;
            let outcomes = file_import::import_files(connection, paths, prefix);
            let keys_error = relations::apply_keys(connection, &store.relations)
                .err()
                .map(|error| error.to_string());
            Ok(ImportResult {
                outcomes,
                keys_error,
            })
        })
    }

    /// The table names an import would create. Without a prefix, it suggests the folder
    /// the files share, else the prefix of the last import.
    pub fn plan_import(&self, paths: &[PathBuf], prefix: Option<String>) -> Result<ImportPlan> {
        let prefix = match prefix {
            Some(prefix) => prefix,
            None => match file_import::suggest_prefix(paths) {
                Some(suggested) => suggested,
                None => {
                    let settings: Settings = json_file::load(&self.data_dir.join(SETTINGS_FILE))?;
                    settings.last_source_prefix
                }
            },
        };
        let existing: Vec<String> = self
            .list_tables()?
            .into_iter()
            .map(|table| table.name)
            .collect();
        Ok(file_import::plan(paths, &prefix, &existing))
    }

    pub fn match_sql(&self, spec: &MatchSpec) -> Result<String> {
        self.database.with_connection(Access::Read, |connection| {
            matching::match_sql(&Catalog::read(connection)?, spec)
        })
    }

    /// Stores the result of `sql` as a table, replacing one of the same name, and returns
    /// the name it got. Keys come off around it, as for an import, so a table that a key
    /// points to can be replaced.
    pub fn save_as_table(&self, name: &str, sql: &str) -> Result<String> {
        let table = file_import::sanitize_name(name);
        if table.is_empty() {
            return Err(Error::InvalidTableName(name.to_owned()));
        }
        let sql = sql.trim().trim_end_matches(';');
        let store: RelationStore = json_file::load(&self.data_dir.join(RELATIONS_FILE))?;
        self.database.with_connection(Access::Write, |connection| {
            relations::apply_keys(connection, &[])?;
            connection.execute_batch(&format!(
                "CREATE OR REPLACE TABLE {} AS {sql}",
                quote_identifier(&table)
            ))?;
            relations::apply_keys(connection, &store.relations)?;
            Ok(table)
        })
    }

    pub fn matrix_overview(&self) -> Result<MatrixOverview> {
        self.database
            .with_connection(Access::Read, matrix::overview)
    }

    pub fn add_to_matrix(&self, source: &CustomerSource) -> Result<CustomerSummary> {
        self.database.with_connection(Access::Write, |connection| {
            matrix::add_customer(connection, source)
        })
    }

    /// Drops the table. Its relations stay, so their keys come back when the file is
    /// imported again; until then they show that the table is missing.
    pub fn delete_table(&self, table: &str) -> Result<()> {
        let store: RelationStore = json_file::load(&self.data_dir.join(RELATIONS_FILE))?;
        let unaffected: Vec<Relation> = store
            .relations
            .into_iter()
            .filter(|relation| {
                !relation.table.eq_ignore_ascii_case(table)
                    && !relation.ref_table.eq_ignore_ascii_case(table)
            })
            .collect();
        self.database.with_connection(Access::Write, |connection| {
            // DuckDB can't drop a table that a foreign key points to.
            relations::apply_keys(connection, &unaffected)?;
            connection.execute_batch(&format!("DROP TABLE {}", quote_identifier(table)))?;
            Ok(())
        })
    }

    pub fn list_relations(&self) -> Result<RelationsOverview> {
        let store: RelationStore = json_file::load(&self.data_dir.join(RELATIONS_FILE))?;
        self.database.with_connection(Access::Read, |connection| {
            relations::overview(connection, &store)
        })
    }

    /// Saves the changed relations first, so they survive a failure to rewrite the keys,
    /// for example while another tool holds the database file.
    fn change_relations(
        &self,
        change: impl FnOnce(&mut RelationStore),
    ) -> Result<RelationsOverview> {
        let path = self.data_dir.join(RELATIONS_FILE);
        let mut store: RelationStore = json_file::load(&path)?;
        change(&mut store);
        json_file::save(&path, &store)?;
        self.database.with_connection(Access::Write, |connection| {
            relations::apply_keys(connection, &store.relations)?;
            relations::overview(connection, &store)
        })
    }

    fn set_share_database(&self, share: bool) -> Result<()> {
        let settings_file = self.data_dir.join(SETTINGS_FILE);
        let mut settings: Settings = json_file::load(&settings_file)?;
        settings.share_database = share;
        json_file::save(&settings_file, &settings)?;
        self.database.set_shared(share);
        Ok(())
    }

    fn status(&self) -> Result<Status> {
        // An in-memory connection, so the status shows even while another tool locks the file.
        let duckdb_version = Connection::open_in_memory()?.version()?;
        let mcp_token = match self.mcp_url {
            Some(_) => Some(self.mcp_token()?),
            None => None,
        };
        Ok(Status {
            duckdb_version,
            data_dir: self.data_dir.clone(),
            database_file: self.database.path().to_path_buf(),
            share_database: self.database.is_shared(),
            mcp_url: self.mcp_url.clone(),
            mcp_token,
        })
    }
}

fn run_query(connection: &Connection, sql: &str) -> Result<QueryResult> {
    let mut statement = connection.prepare(sql)?;
    let mut rows = statement.query([])?;
    let columns = rows
        .as_ref()
        .map(|statement| statement.column_names())
        .unwrap_or_default();
    let mut collected = Vec::new();
    let mut truncated = false;
    while let Some(row) = rows.next()? {
        if collected.len() == ROW_LIMIT {
            truncated = true;
            break;
        }
        let values = (0..columns.len())
            .map(|index| row.get::<_, DuckValue>(index).map(result_json::to_json))
            .collect::<duckdb::Result<Vec<_>>>()?;
        collected.push(values);
    }
    Ok(QueryResult {
        columns,
        rows: collected,
        truncated,
    })
}

fn save_new_token(path: &Path) -> Result<String> {
    let token = random_token();
    fs::write(path, &token).map_err(Error::io(format!("writing {}", path.display())))?;
    Ok(token)
}

/// 128 bits from the OS-seeded keys of std's `RandomState`; enough for a token that only
/// keeps other local processes and web pages away from a localhost endpoint.
fn random_token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    (0..2)
        .map(|part: u64| {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u64(part);
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

fn parse<T: DeserializeOwned>(command: &str, args: Value) -> Result<T> {
    let args = if args.is_null() {
        Value::Object(Default::default())
    } else {
        args
    };
    serde_json::from_value(args).map_err(|source| Error::InvalidArguments {
        command: command.to_owned(),
        source,
    })
}

fn to_json<T: Serialize>(value: T) -> Result<Value> {
    serde_json::to_value(value).map_err(Error::Serialize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scratch_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("matchduck-session-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        dir
    }

    /// The format number in the file header, after the checksum and the magic `DUCK`.
    fn storage_version(path: &Path) -> u64 {
        let header = fs::read(path).expect("read database file");
        assert_eq!(&header[8..12], b"DUCK");
        u64::from_le_bytes(header[12..20].try_into().expect("8 bytes"))
    }

    #[test]
    fn shared_database_reads_writes_and_stays_readable_for_duckdb_1_4() {
        let dir = scratch_dir("shared");
        let session = Session::open(dir.clone()).unwrap();

        assert_eq!(session.handle("listTables", json!({})).unwrap(), json!([]));
        session
            .query("CREATE TABLE Ort AS SELECT 1 AS OrtID, 'Achern' AS Ort")
            .unwrap();
        let result = session.query("SELECT Ort FROM Ort").unwrap();

        assert_eq!(result.rows, vec![vec![json!("Achern")]]);
        assert_eq!(storage_version(&dir.join(DATABASE_FILE)), 67);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn referenced_tables_can_be_reimported_and_deleted_without_losing_the_relation() {
        let dir = scratch_dir("relations");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("Adresse.csv"),
            "AdresseID,Strasse\n1,Parkanlage 2a\n",
        )
        .unwrap();
        fs::write(dir.join("Theater.csv"), "TheaterID,AdresseID\n10,1\n").unwrap();
        let session = Session::open(dir.clone()).unwrap();
        session
            .import_files(&[dir.join("Adresse.csv"), dir.join("Theater.csv")], "")
            .unwrap();
        let suggested = session.list_relations().unwrap().suggestions;
        assert_eq!(suggested.len(), 1);
        session
            .handle("addRelation", json!({ "relation": suggested[0] }))
            .unwrap();

        fs::write(
            dir.join("Adresse.csv"),
            "AdresseID,Strasse\n1,Parkanlage 2a\n2,Alleenstr. 24\n",
        )
        .unwrap();
        let result = session
            .import_files(&[dir.join("Adresse.csv")], "")
            .unwrap();

        assert!(result.keys_error.is_none());
        let overview = session.list_relations().unwrap();
        assert!(overview.relations[0].has_key);
        assert_eq!(
            session.query("SELECT count(*) FROM Adresse").unwrap().rows,
            vec![vec![json!(2)]]
        );

        session
            .handle("deleteTable", json!({ "table": "Adresse" }))
            .unwrap();
        let deleted = &session.list_relations().unwrap().relations[0];
        assert_eq!(
            deleted.problem.as_deref(),
            Some("The table Adresse doesn't exist.")
        );
        assert_eq!(session.list_tables().unwrap().len(), 1);

        session
            .import_files(&[dir.join("Adresse.csv")], "")
            .unwrap();
        assert!(session.list_relations().unwrap().relations[0].has_key);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_match_result_can_be_saved_as_a_table_and_matched_again() {
        let dir = scratch_dir("match");
        let session = Session::open(dir.clone()).unwrap();
        session
            .query("CREATE TABLE vs_Theater AS SELECT * FROM (VALUES (1, 123), (2, 555)) t(TheaterID, FFANr)")
            .unwrap();
        session
            .query("CREATE TABLE sharc_Kino AS SELECT * FROM (VALUES (10, 123), (20, 777)) t(KinoID, FFA)")
            .unwrap();
        let sql = session
            .handle(
                "matchSql",
                json!({ "spec": { "left": "vs_Theater", "leftColumn": "FFANr", "right": "sharc_Kino",
                                  "rightColumn": "FFA", "join": "all", "ignoreZero": true } }),
            )
            .unwrap()["sql"]
            .as_str()
            .unwrap()
            .to_owned();

        let saved = session
            .handle(
                "saveAsTable",
                json!({ "name": "Kinos gesamt", "sql": format!("{sql};") }),
            )
            .unwrap();

        assert_eq!(saved["table"], json!("Kinos_gesamt"));
        assert_eq!(
            session
                .query("SELECT match_key, found_in FROM Kinos_gesamt ORDER BY match_key")
                .unwrap()
                .rows,
            vec![
                vec![json!("123"), json!("both")],
                vec![json!("555"), json!("vs")],
                vec![json!("777"), json!("sharc")],
            ]
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn share_setting_is_saved_and_survives_a_restart() {
        let dir = scratch_dir("setting");
        let session = Session::open(dir.clone()).unwrap();
        session
            .handle("setShareDatabase", json!({ "share": false }))
            .unwrap();
        session
            .query("CREATE TABLE kept AS SELECT 1 AS id")
            .unwrap();
        drop(session);

        let reopened = Session::open(dir.clone()).unwrap();
        let status = reopened.handle("status", json!({})).unwrap();

        assert_eq!(status["shareDatabase"], json!(false));
        assert_eq!(reopened.list_tables().unwrap()[0].name, "kept");
        fs::remove_dir_all(dir).ok();
    }
}

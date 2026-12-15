//! The one command surface of the app. The Tauri shell and the dev server both
//! forward `(command, JSON args)` here, so the UI talks to the same code either way.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use chrono::{DateTime, Utc};
use duckdb::Connection;
use duckdb::types::Value as DuckValue;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::backup::{self, Backup, Outcome};
use crate::catalog::{Catalog, quote_identifier};
use crate::database::{self, Access, Database, in_transaction};
use crate::decisions_file::{self, LoadMode, LoadReport, Saved};
use crate::error::{Error, Result};
use crate::export::{self, ExportResult, ExportTarget};
use crate::file_import::{self, ImportOutcome, ImportPlan};
use crate::fill::{
    self, AssessmentChange, AssessmentVerdict, DecidedBy, DecisionChange, FillCustomer, FillDefinition, FillPage, FillRow,
    FillStatus, FillStore,
};
use crate::fill_details::{self, FillDetails};
use crate::json_file;
use crate::knowledge::{KnowledgeEntry, KnowledgeStore};
use crate::matching::{self, MatchSpec};
use crate::matrix::{self, CustomerSource, CustomerSummary, FillSource, MatrixOverview};
use crate::reference::{
    self, IssueAssessmentChange, IssueVerdict, ReferenceIssue, ReferenceOverview, ReferenceSource, ReferenceStore,
};
use crate::reference_details::{self, IssueDetails};
use crate::relations::{self, Relation, RelationStore, RelationsOverview};
use crate::result_json;
use crate::settings::Settings;
use crate::tables::{self, TableInfo};
use crate::theater_source::{self, TheaterSource};
use crate::transfer::{self, CustomerManifest, Exported, ReferenceManifest, Save, TransferPreview, TransferResult};

/// Larger results are cut off, so one careless `SELECT *` can't flood the webview or the MCP client.
pub const ROW_LIMIT: usize = 1000;
const MCP_TOKEN_FILE: &str = "mcp-token";
const DATABASE_FILE: &str = "matchduck.duckdb";
const SETTINGS_FILE: &str = "settings.json";
const RELATIONS_FILE: &str = "relations.json";
const REFERENCE_FILE: &str = "reference.json";
const FILL_FILE: &str = "fill.json";
const KNOWLEDGE_FILE: &str = "knowledge.json";

pub struct Session {
    database: Database,
    data_dir: PathBuf,
    mcp_url: Option<String>,
    /// Why the last backup failed; cleared by the next one that works.
    backup_problem: Mutex<Option<String>>,
    /// Counts the assistant's changes over MCP, so the UI can poll for them cheaply and reload.
    assistant_changes: AtomicU64,
    focus_undo: Mutex<HashMap<(String, String), FocusUndo>>,
    clock: Box<dyn Fn() -> DateTime<Utc> + Send + Sync>,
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
    backup_folder: Option<PathBuf>,
    /// UTC, of the newest backup in the data folder.
    last_backup_at: Option<String>,
    backup_problem: Option<String>,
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
struct FillSourceArgs {
    source: FillSource,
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
struct ReferenceSourceArgs {
    source: ReferenceSource,
}

#[derive(Deserialize)]
struct AddKnowledgeArgs {
    topic: String,
    text: String,
}

#[derive(Deserialize)]
struct RemoveKnowledgeArgs {
    id: u32,
}

#[derive(Deserialize)]
struct ReferenceIssueArgs {
    key: String,
}

#[derive(Deserialize)]
struct AssessReferenceArgs {
    key: String,
    /// None removes the assessment.
    assessment: Option<IssueAssessmentChange>,
}

#[derive(Deserialize)]
struct ConfirmReferenceArgs {
    /// None confirms all of the assistant's assessments.
    keys: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct NameArgs {
    name: String,
}

#[derive(Deserialize)]
struct RunFillArgs {
    customer: String,
    source: TheaterSource,
}

#[derive(Deserialize)]
struct FillRowsArgs {
    customer: String,
    /// None lists every status.
    status: Option<FillStatus>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DecideFillArgs {
    customer: String,
    theater_id: String,
    decision: DecisionChange,
}

// Keep the original decision on the server, including its provenance and timestamp.
struct FocusUndo {
    run: String,
    before: Option<fill::Decided>,
    after: fill::Decided,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FocusDecisionArgs {
    customer: String,
    theater_id: String,
    decision: Option<DecisionChange>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FillDetailsArgs {
    customer: String,
    theater_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssessFillArgs {
    customer: String,
    theater_id: String,
    /// None clears the assessment.
    assessment: Option<AssessmentChange>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConfirmFillArgs {
    customer: String,
    /// None confirms all of the assistant's decisions and assessments.
    theater_ids: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct PreviewFillArgs {
    customer: String,
    /// None writes for `dbo.Theater`, `TheaterID`, and `FFANr`.
    target: Option<ExportTarget>,
}

#[derive(Deserialize)]
struct ExportFillArgs {
    customer: String,
    directory: PathBuf,
    target: Option<ExportTarget>,
}

#[derive(Deserialize)]
struct SaveDecisionsArgs {
    customer: String,
    directory: PathBuf,
}

#[derive(Deserialize)]
struct LoadDecisionsArgs {
    file: PathBuf,
    mode: LoadMode,
}

#[derive(Deserialize)]
struct DirectoryArgs {
    directory: PathBuf,
}

#[derive(Deserialize)]
struct PackageArgs {
    customer: String,
    directory: PathBuf,
}

#[derive(Deserialize)]
struct FileArgs {
    file: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FillScript {
    script: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecidedFill {
    pub row: FillRow,
    pub customer: FillCustomer,
}

#[derive(Deserialize)]
struct BackupFolderArgs {
    /// None stops copying backups to a second folder.
    folder: Option<PathBuf>,
}

#[derive(Deserialize)]
struct RelationArgs {
    relation: Relation,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub outcomes: Vec<ImportOutcome>,
    /// Retained for older clients. Key failures now fail the affected table import.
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
            backup_problem: Mutex::new(None),
            assistant_changes: AtomicU64::new(0),
            focus_undo: Mutex::default(),
            clock: Box::new(Utc::now),
        })
    }

    /// The time backups are named and dated by; tests move it instead of sleeping.
    #[cfg(test)]
    pub(crate) fn with_clock(mut self, clock: impl Fn() -> DateTime<Utc> + Send + Sync + 'static) -> Session {
        self.clock = Box::new(clock);
        self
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
            "addFillToMatrix" => {
                let args: FillSourceArgs = parse(command, args)?;
                to_json(self.add_fill_to_matrix(&args.source)?)
            }
            "removeFromMatrix" => {
                let args: CustomerNameArgs = parse(command, args)?;
                to_json(self.database.with_connection(Access::Write, |connection| {
                    matrix::remove_customer(connection, &args.customer)
                })?)
            }
            "deleteTable" => {
                let args: TableArgs = parse(command, args)?;
                self.delete_table(&args.table)?;
                Ok(Value::Null)
            }
            "suggestTheaterSource" => {
                let args: TableArgs = parse(command, args)?;
                to_json(self.suggest_theater_source(&args.table)?)
            }
            "referenceOverview" => to_json(self.reference_overview()?),
            "setReferenceSource" => {
                let args: ReferenceSourceArgs = parse(command, args)?;
                to_json(self.set_reference_source(args.source)?)
            }
            "removeReferenceSource" => {
                let args: NameArgs = parse(command, args)?;
                to_json(self.remove_reference_source(&args.name)?)
            }
            "rebuildReference" => to_json(self.rebuild_reference()?),
            "knowledge" => to_json(self.knowledge()?.entries),
            "assistantChanges" => to_json(self.assistant_changes.load(Ordering::Relaxed)),
            "addKnowledge" => {
                let args: AddKnowledgeArgs = parse(command, args)?;
                self.add_knowledge(&args.topic, &args.text, DecidedBy::Person)?;
                to_json(self.knowledge()?.entries)
            }
            "removeKnowledge" => {
                let args: RemoveKnowledgeArgs = parse(command, args)?;
                let path = self.data_dir.join(KNOWLEDGE_FILE);
                let mut store: KnowledgeStore = json_file::load(&path)?;
                store.remove(args.id);
                json_file::save(&path, &store)?;
                to_json(store.entries)
            }
            "referenceIssueDetails" => {
                let args: ReferenceIssueArgs = parse(command, args)?;
                to_json(self.reference_issue_details(&args.key)?)
            }
            "assessReferenceIssue" => {
                let args: AssessReferenceArgs = parse(command, args)?;
                to_json(self.assess_reference_issue(&args.key, args.assessment)?)
            }
            "confirmReferenceAssessments" => {
                let args: ConfirmReferenceArgs = parse(command, args)?;
                to_json(self.confirm_reference_assessments(args.keys.as_deref())?)
            }
            "fillOverview" => to_json(self.fill_overview()?),
            "runFill" => {
                let args: RunFillArgs = parse(command, args)?;
                to_json(self.run_fill(&args.customer, args.source)?)
            }
            "fillRows" => {
                let args: FillRowsArgs = parse(command, args)?;
                to_json(self.fill_rows(&args.customer, args.status)?)
            }
            "fillDetails" => {
                let args: FillDetailsArgs = parse(command, args)?;
                to_json(self.fill_details(&args.customer, &args.theater_id)?)
            }
            "decideFill" => {
                let args: DecideFillArgs = parse(command, args)?;
                to_json(self.decide_fill(&args.customer, &args.theater_id, args.decision)?)
            }
            "focusDecision" => {
                let args: FocusDecisionArgs = parse(command, args)?;
                to_json(self.focus_decision(&args.customer, &args.theater_id, args.decision)?)
            }
            "assessFillDifference" => {
                let args: AssessFillArgs = parse(command, args)?;
                to_json(self.assess_fill(&args.customer, &args.theater_id, args.assessment)?)
            }
            "confirmFillDecisions" => {
                let args: ConfirmFillArgs = parse(command, args)?;
                to_json(self.confirm_fill(&args.customer, args.theater_ids.as_deref())?)
            }
            "removeFillCustomer" => {
                let args: CustomerNameArgs = parse(command, args)?;
                to_json(self.remove_fill_customer(&args.customer)?)
            }
            "previewFillScript" => {
                let args: PreviewFillArgs = parse(command, args)?;
                to_json(FillScript {
                    script: self.preview_fill_script(&args.customer, &args.target.unwrap_or_default())?,
                })
            }
            "exportFill" => {
                let args: ExportFillArgs = parse(command, args)?;
                to_json(self.export_fill(&args.customer, &args.directory, &args.target.unwrap_or_default())?)
            }
            "saveDecisions" => {
                let args: SaveDecisionsArgs = parse(command, args)?;
                to_json(self.save_decisions(&args.customer, &args.directory)?)
            }
            "loadDecisions" => {
                let args: LoadDecisionsArgs = parse(command, args)?;
                to_json(self.load_decisions(&args.file, args.mode)?)
            }
            "exportReference" => {
                let args: DirectoryArgs = parse(command, args)?;
                to_json(self.export_reference(&args.directory)?)
            }
            "createPackage" => {
                let args: PackageArgs = parse(command, args)?;
                to_json(self.create_package(&args.customer, &args.directory)?)
            }
            "inspectTransferFile" => {
                let args: FileArgs = parse(command, args)?;
                to_json(self.inspect_transfer_file(&args.file)?)
            }
            "openTransferFile" => {
                let args: FileArgs = parse(command, args)?;
                to_json(self.open_transfer_file(&args.file)?)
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
                to_json(self.database.with_connection(Access::Read, |connection| {
                    let path = self.data_dir.join(RELATIONS_FILE);
                    let mut store: RelationStore = json_file::load(&path)?;
                    store.dismiss(args.relation);
                    let overview = relations::overview(connection, &store)?;
                    json_file::save(&path, &store)?;
                    Ok(overview)
                })?)
            }
            "applyKeys" => to_json(self.change_relations(|_| {})?),
            "setShareDatabase" => {
                let args: ShareArgs = parse(command, args)?;
                self.set_share_database(args.share)?;
                to_json(self.status()?)
            }
            "listBackups" => to_json(self.list_backups()),
            "restoreBackup" => {
                let args: NameArgs = parse(command, args)?;
                to_json(self.restore_backup(&args.name)?)
            }
            "setBackupFolder" => {
                let args: BackupFolderArgs = parse(command, args)?;
                self.set_backup_folder(args.folder)?;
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
        let settings_file = self.data_dir.join(SETTINGS_FILE);
        let mut settings: Settings = json_file::load(&settings_file)?;
        settings.last_source_prefix = prefix.to_owned();
        json_file::save(&settings_file, &settings)?;
        self.database.with_connection(Access::Write, |connection| {
            let store: RelationStore = json_file::load(&self.data_dir.join(RELATIONS_FILE))?;
            let outcomes = file_import::import_with_relations(connection, paths, prefix, &store.relations);
            Ok(ImportResult { outcomes, keys_error: None })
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
        self.database.with_connection(Access::Write, |connection| {
            let store: RelationStore = json_file::load(&self.data_dir.join(RELATIONS_FILE))?;
            file_import::replace_table(connection, &table, &store.relations, || {
                connection.execute_batch(&format!(
                    "CREATE OR REPLACE TABLE {} AS {sql}",
                    quote_identifier(&table)
                ))?;
                Ok(())
            })?;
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

    pub fn add_fill_to_matrix(&self, source: &FillSource) -> Result<CustomerSummary> {
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Write, |connection| {
            matrix::add_from_fill(connection, source)
        })
    }

    pub fn suggest_theater_source(&self, table: &str) -> Result<TheaterSource> {
        self.database.with_connection(Access::Read, |connection| {
            theater_source::suggest(&Catalog::read(connection)?, table)
        })
    }

    pub fn reference_overview(&self) -> Result<ReferenceOverview> {
        self.database.with_connection(Access::Read, |connection| {
            let store: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
            reference::overview(connection, &store)
        })
    }

    /// Reload the source and recompute issues before saving its definition.
    pub fn set_reference_source(&self, source: ReferenceSource) -> Result<ReferenceOverview> {
        let name = source.name.trim().to_owned();
        self.database.with_connection(Access::Write, |connection| {
            let mut store: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
            store.set(source)?;
            self.save_transaction(connection, backup::Kind::Reference, &store, || {
                reference::load_in_transaction(connection, &store, Some(&name))?;
                reference::overview(connection, &store)
            })
        })
    }

    pub fn remove_reference_source(&self, name: &str) -> Result<ReferenceOverview> {
        self.database.with_connection(Access::Write, |connection| {
            let mut store: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
            store.remove(name);
            self.save_transaction(connection, backup::Kind::Reference, &store, || {
                reference::remove_missing_in_transaction(connection, &store)?;
                reference::overview(connection, &store)
            })
        })
    }

    /// Reloads every source whose tables exist, for use after importing a newer export.
    pub fn rebuild_reference(&self) -> Result<ReferenceOverview> {
        self.database.with_connection(Access::Write, |connection| {
            let store: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
            in_transaction(connection, || {
                if store.sources.is_empty() {
                    reference::remove_missing_in_transaction(connection, &store)?;
                } else {
                    reference::load_in_transaction(connection, &store, None)?;
                }
                reference::overview(connection, &store)
            })
        })
    }

    /// The notes in `knowledge.json`, which the assistant reads in its briefing.
    fn note_assistant_change(&self) {
        self.assistant_changes.fetch_add(1, Ordering::Relaxed);
    }

    pub fn knowledge(&self) -> Result<KnowledgeStore> {
        json_file::load(&self.data_dir.join(KNOWLEDGE_FILE))
    }

    pub fn add_knowledge(&self, topic: &str, text: &str, by: DecidedBy) -> Result<KnowledgeEntry> {
        let path = self.data_dir.join(KNOWLEDGE_FILE);
        let mut store: KnowledgeStore = json_file::load(&path)?;
        let entry = store.add(topic, text, by)?;
        json_file::save(&path, &store)?;
        if by == DecidedBy::Assistant {
            self.note_assistant_change();
        }
        Ok(entry)
    }

    /// The details of one difference, for the Reference page and the MCP tool `reference_details`.
    pub fn reference_issue_details(&self, key: &str) -> Result<IssueDetails> {
        self.database.with_connection(Access::Read, |connection| {
            let store: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
            reference_details::details(connection, &store, key)
        })
    }

    /// One undo per theater, so Back still works after the notification disappears.
    fn focus_decision(
        &self,
        customer: &str,
        theater_id: &str,
        decision: Option<DecisionChange>,
    ) -> Result<DecidedFill> {
        let mut history = self.focus_undo.lock().unwrap_or_else(|e| e.into_inner());
        let key = (customer.trim().to_ascii_lowercase(), theater_id.trim().to_owned());
        let mut replacement = None;
        let result = self.change_fill_row(theater_id, |connection, store| {
            let index = store.position(customer).ok_or_else(|| fill::no_customer(customer))?;
            let current = store.customers[index].decisions.get(&key.1).cloned();
            let run = connection.query_row(
                &format!("SELECT CAST(ran_at AS VARCHAR) FROM {} WHERE lower(customer) = lower(?)", fill::RUNS_TABLE),
                [&store.customers[index].name],
                |row| row.get::<_, String>(0),
            )?;
            if let Some(change) = decision {
                let definition = fill::decide(connection, store, customer, theater_id, change)?;
                let after = definition.decisions.get(&key.1).cloned()
                    .ok_or_else(|| Error::Match("Choose a number or reject it.".into()))?;
                replacement = Some(FocusUndo { run, before: current, after });
                Ok(definition)
            } else {
                let saved = history.get(&key)
                    .filter(|saved| saved.run == run && current.as_ref() == Some(&saved.after))
                    .ok_or_else(|| Error::Match("This decision has changed. Reload the review before continuing.".into()))?;
                fill::decide(connection, store, customer, theater_id, DecisionChange::Clear)?;
                let definition = &mut store.customers[index];
                if let Some(previous) = &saved.before {
                    definition.decisions.insert(key.1.clone(), previous.clone());
                }
                Ok(definition.clone())
            }
        })?;
        if let Some(saved) = replacement {
            history.insert(key, saved);
        } else {
            history.remove(&key);
        }
        Ok(result)
    }

    /// A person's assessment of a difference, which settles it at once; None removes the
    /// stored one, a person's or the assistant's.
    pub fn assess_reference_issue(
        &self,
        key: &str,
        assessment: Option<IssueAssessmentChange>,
    ) -> Result<ReferenceOverview> {
        self.change_reference_assessments(|connection, store| reference::assess(connection, store, key, assessment))
    }

    /// Confirms the assistant's assessments of these differences, or of all, which settles them.
    pub fn confirm_reference_assessments(&self, keys: Option<&[String]>) -> Result<ReferenceOverview> {
        self.change_reference_assessments(|_, store| {
            reference::confirm(store, keys);
            Ok(())
        })
    }

    fn change_reference_assessments(
        &self,
        change: impl FnOnce(&Connection, &mut ReferenceStore) -> Result<()>,
    ) -> Result<ReferenceOverview> {
        self.database.with_connection(Access::Write, |connection| {
            let mut store: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
            change(connection, &mut store)?;
            self.save_transaction(connection, backup::Kind::Reference, &store, || {
                reference::remove_missing_in_transaction(connection, &store)?;
                reference::overview(connection, &store)
            })
        })
    }

    /// The open differences between two cinemas, for the MCP tool `reference_issues`: all
    /// that match, and how many of them come before `offset`.
    pub fn assistant_reference_issues(
        &self,
        settled: bool,
        unassessed_only: bool,
        offset: usize,
        limit: usize,
    ) -> Result<(usize, Vec<ReferenceIssue>)> {
        let issues: Vec<ReferenceIssue> = self
            .reference_overview()?
            .issues
            .into_iter()
            .filter(|issue| issue.b.is_some() && issue.settled == settled)
            .filter(|issue| settled || !unassessed_only || issue.assessment.is_none())
            .collect();
        Ok((issues.len(), issues.into_iter().skip(offset).take(limit).collect()))
    }

    /// The assistant's assessment of a difference, for the MCP tool `reference_assess`; None
    /// clears it. It is saved in `reference.json` and settles nothing.
    pub fn assistant_assess_reference(
        &self,
        key: &str,
        verdict: Option<IssueVerdict>,
        note: &str,
    ) -> Result<ReferenceIssue> {
        self.database.with_connection(Access::Read, |connection| {
            let mut store: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
            let issue = reference::assistant_assess(connection, &mut store, key, verdict, note)?;
            self.save_backed_up(backup::Kind::Reference, &store)?;
            Ok(issue)
        })
        .inspect(|_| self.note_assistant_change())
    }

    /// Empty before the first run; reading creates nothing, apart from bringing fill tables
    /// of an older version up to date.
    pub fn fill_overview(&self) -> Result<Vec<FillCustomer>> {
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Read, |connection| {
            let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            fill::overview(connection, &store)
        })
    }

    /// Keep the customer's decisions and save its source only after a successful run.
    pub fn run_fill(&self, customer: &str, source: TheaterSource) -> Result<FillCustomer> {
        self.database.with_connection(Access::Write, |connection| {
            let mut store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            let definition = store.set(customer, source)?.clone();
            self.save_transaction(connection, backup::Kind::Fill, &store, || {
                fill::run_in_transaction(connection, &definition)
            })
        })
    }

    pub fn fill_rows(&self, customer: &str, status: Option<FillStatus>) -> Result<Vec<FillRow>> {
        self.database.with_connection(Access::Read, |connection| {
            fill::rows(connection, customer, status, ROW_LIMIT)
        })
    }

    /// The details of one theater of the last run, for the review and the MCP tool `fill_details`.
    pub fn fill_details(&self, customer: &str, theater_id: &str) -> Result<FillDetails> {
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Read, |connection| {
            let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            let references: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
            fill_details::details(connection, &store, &references, customer, theater_id)
        })
    }

    /// A person's decision; it replaces the assistant's, if any.
    pub fn decide_fill(
        &self,
        customer: &str,
        theater_id: &str,
        decision: DecisionChange,
    ) -> Result<DecidedFill> {
        self.change_fill_row(theater_id, |connection, store| {
            fill::decide(connection, store, customer, theater_id, decision)
        })
    }

    /// A person's assessment of a difference; None clears it.
    pub fn assess_fill(
        &self,
        customer: &str,
        theater_id: &str,
        assessment: Option<AssessmentChange>,
    ) -> Result<DecidedFill> {
        self.change_fill_row(theater_id, |connection, store| {
            fill::assess(connection, store, customer, theater_id, assessment)
        })
    }

    /// Confirms the assistant's decisions and assessments for these theaters, or all of them.
    pub fn confirm_fill(&self, customer: &str, theater_ids: Option<&[String]>) -> Result<FillCustomer> {
        self.database.with_connection(Access::Write, |connection| {
            let mut store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            if fill::needs_upgrade(connection)? {
                fill::upgrade(connection)?;
            }
            let definition = fill::confirm(&mut store, customer, theater_ids)?;
            self.save_transaction(connection, backup::Kind::Fill, &store, || {
                fill::mirror_decisions_in_transaction(connection, &definition)?;
                fill::customer_summary(connection, &definition)
            })
        })
    }

    /// The assistant's decision on a review row, for the MCP tool `fill_decide`.
    pub fn assistant_decide_fill(
        &self,
        customer: &str,
        theater_id: &str,
        decision: DecisionChange,
        note: &str,
    ) -> Result<DecidedFill> {
        self.change_fill_row(theater_id, |connection, store| {
            fill::assistant_decide(connection, store, customer, theater_id, decision, note)
        })
        .inspect(|_| self.note_assistant_change())
    }

    /// The assistant's assessment of a difference, for the MCP tool `fill_assess`; None clears it.
    pub fn assistant_assess_fill(
        &self,
        customer: &str,
        theater_id: &str,
        verdict: Option<AssessmentVerdict>,
        note: &str,
    ) -> Result<DecidedFill> {
        self.change_fill_row(theater_id, |connection, store| {
            fill::assistant_assess(connection, store, customer, theater_id, verdict, note)
        })
        .inspect(|_| self.note_assistant_change())
    }

    /// A page of `review` or `differs` rows for the MCP tool `fill_rows`.
    pub fn assistant_fill_rows(
        &self,
        customer: &str,
        status: FillStatus,
        undecided_only: bool,
        offset: usize,
        limit: usize,
    ) -> Result<FillPage> {
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Read, |connection| {
            let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            let index = store.position(customer).ok_or_else(|| fill::no_customer(customer))?;
            let name = store.customers[index].name.clone();
            fill::page(connection, &name, status, undecided_only, offset, limit)
        })
    }

    /// Mirror the change and save `fill.json` under the database's lock,
    /// so a decision of the assistant and one of a person can't drop each other.
    fn change_fill_row(
        &self,
        theater_id: &str,
        change: impl FnOnce(&Connection, &mut FillStore) -> Result<FillDefinition>,
    ) -> Result<DecidedFill> {
        self.database.with_connection(Access::Write, |connection| {
            let mut store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            if fill::needs_upgrade(connection)? {
                fill::upgrade(connection)?;
            }
            let definition = change(connection, &mut store)?;
            self.save_transaction(connection, backup::Kind::Fill, &store, || {
                fill::mirror_decisions_in_transaction(connection, &definition)?;
                Ok(DecidedFill {
                    row: fill::row(connection, &definition.name, theater_id)?,
                    customer: fill::customer_summary(connection, &definition)?,
                })
            })
        })
    }

    /// Fill tables of an older version lack columns that reading needs; reading checks
    /// first and only then opens the database for writing.
    fn upgrade_fill_tables(&self) -> Result<()> {
        if self.database.with_connection(Access::Read, fill::needs_upgrade)? {
            self.database.with_connection(Access::Write, fill::upgrade)?;
        }
        Ok(())
    }

    pub fn remove_fill_customer(&self, customer: &str) -> Result<Vec<FillCustomer>> {
        self.database.with_connection(Access::Write, |connection| {
            let mut store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            store.remove(customer);
            self.save_transaction(connection, backup::Kind::Fill, &store, || {
                fill::remove_customer_in_transaction(connection, customer)?;
                fill::overview(connection, &store)
            })
        })
    }

    /// The fill script as `exportFill` writes it, without the byte-order mark.
    pub fn preview_fill_script(&self, customer: &str, target: &ExportTarget) -> Result<String> {
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Read, |connection| {
            let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            export::preview(connection, &store, customer, target)
        })
    }

    /// Writes the fill script, its undo script, the report, the conflicts, and the decisions file
    /// into `directory`.
    pub fn export_fill(&self, customer: &str, directory: &Path, target: &ExportTarget) -> Result<ExportResult> {
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Read, |connection| {
            let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            export::export(connection, &store, customer, directory, target)
        })
    }

    /// Writes the customer's decisions file into `directory`.
    pub fn save_decisions(&self, customer: &str, directory: &Path) -> Result<Saved> {
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Read, |connection| {
            let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            decisions_file::save_into(connection, &store, customer, directory, (self.clock)())
        })
    }

    /// Loads a decisions file into `fill.json` by `mode`, saved and mirrored under the database's lock.
    pub fn load_decisions(&self, file: &Path, mode: LoadMode) -> Result<LoadReport> {
        let file = decisions_file::read(file)?;
        self.database.with_connection(Access::Write, |connection| {
            let mut store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            if fill::needs_upgrade(connection)? {
                fill::upgrade(connection)?;
            }
            let path = self.data_dir.join(FILL_FILE);
            let mut pending = json_file::Replacement::default();
            let result = decisions_file::load(connection, &mut store, &file, mode, |store| {
                // The decisions here can't be brought back from the file that replaces them.
                self.back_up_now(backup::Kind::Fill)?;
                pending.replace(&path, || json_file::save(&path, store))
            });
            let report = pending.finish(result)?;
            if mode != LoadMode::Preview {
                self.after_save(backup::Kind::Fill);
            }
            Ok(report)
        })
    }

    /// Writes the reference file into `directory`.
    pub fn export_reference(&self, directory: &Path) -> Result<Exported<ReferenceManifest>> {
        self.database.with_connection(Access::Write, |connection| {
            let store: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
            transfer::export_reference(connection, store, directory, (self.clock)())
        })
    }

    /// Writes the customer's package into `directory`.
    pub fn create_package(&self, customer: &str, directory: &Path) -> Result<Exported<CustomerManifest>> {
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Write, |connection| {
            let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            transfer::create_package(connection, &store, customer, directory, (self.clock)())
        })
    }

    /// What opening a reference file or a package would do; changes nothing.
    pub fn inspect_transfer_file(&self, file: &Path) -> Result<TransferPreview> {
        self.database.with_connection(Access::Read, |connection| {
            let references: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
            let fills: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            transfer::inspect(connection, file, &references, &fills)
        })
    }

    /// Opens a reference file or a package in one command, since an attached file lasts one connection.
    pub fn open_transfer_file(&self, file: &Path) -> Result<TransferResult> {
        self.database.with_connection(Access::Write, |connection| {
            let relations: RelationStore = json_file::load(&self.data_dir.join(RELATIONS_FILE))?;
            let references: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
            let fills: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
            let mut pending = json_file::Replacement::default();
            let result = transfer::open(connection, file, &references, fills, &relations.relations, |save| {
                match save {
                    Save::ReferenceBackup => self.back_up_now(backup::Kind::Reference),
                    Save::Reference(store) => {
                        let path = self.data_dir.join(REFERENCE_FILE);
                        pending.replace(&path, || json_file::save(&path, store))
                    }
                    Save::Fill(store) => {
                        let path = self.data_dir.join(FILL_FILE);
                        pending.replace(&path, || json_file::save(&path, store))
                    }
                }
            });
            let imported = pending.finish(result)?;
            self.after_save(match imported.kind {
                transfer::Kind::MatchduckReference => backup::Kind::Reference,
                transfer::Kind::MatchduckCustomer => backup::Kind::Fill,
            });
            Ok(imported)
        })
    }

    /// Drops the table. Its relations stay, so their keys come back when the file is
    /// imported again; until then they show that the table is missing.
    pub fn delete_table(&self, table: &str) -> Result<()> {
        self.database.with_connection(Access::Write, |connection| {
            let store: RelationStore = json_file::load(&self.data_dir.join(RELATIONS_FILE))?;
            let unaffected: Vec<Relation> = store.relations.into_iter()
                .filter(|relation| {
                    !relation.table.eq_ignore_ascii_case(table)
                        && !relation.ref_table.eq_ignore_ascii_case(table)
                })
                .collect();
            in_transaction(connection, || {
                relations::apply_keys_in_transaction(connection, &unaffected)?;
                connection.execute_batch(&format!("DROP TABLE {}", quote_identifier(table)))?;
                Ok(())
            })
        })
    }

    pub fn list_relations(&self) -> Result<RelationsOverview> {
        self.database.with_connection(Access::Read, |connection| {
            let store: RelationStore = json_file::load(&self.data_dir.join(RELATIONS_FILE))?;
            relations::overview(connection, &store)
        })
    }

    /// Save a relation change only when its keys and overview can be rebuilt.
    fn change_relations(
        &self,
        change: impl FnOnce(&mut RelationStore),
    ) -> Result<RelationsOverview> {
        self.database.with_connection(Access::Write, |connection| {
            let path = self.data_dir.join(RELATIONS_FILE);
            let mut store: RelationStore = json_file::load(&path)?;
            change(&mut store);
            self.save_file_transaction(connection, &path, &store, || {
                relations::apply_keys_in_transaction(connection, &store.relations)?;
                relations::overview(connection, &store)
            })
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

    /// Finish all database work, including the response, before publishing the file.
    fn save_file_transaction<T>(
        &self,
        connection: &Connection,
        path: &Path,
        store: &impl Serialize,
        work: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        let mut file = json_file::Replacement::default();
        let result = in_transaction(connection, || {
            let value = work()?;
            file.replace(path, || json_file::save(path, store))?;
            Ok(value)
        });
        file.finish(result)
    }

    fn save_transaction<T>(
        &self,
        connection: &Connection,
        kind: backup::Kind,
        store: &impl Serialize,
        work: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        let value = self.save_file_transaction(connection, &self.data_dir.join(kind.file()), store, work)?;
        self.after_save(kind);
        Ok(value)
    }

    fn save_backed_up<T: Serialize>(&self, kind: backup::Kind, value: &T) -> Result<()> {
        json_file::save(&self.data_dir.join(kind.file()), value)?;
        self.after_save(kind);
        Ok(())
    }

    fn after_save(&self, kind: backup::Kind) {
        let second = json_file::load::<Settings>(&self.data_dir.join(SETTINGS_FILE))
            .ok()
            .and_then(|settings| settings.backup_folder);
        match backup::after_save(&self.data_dir, second.as_deref(), kind, (self.clock)()) {
            Outcome::NotDue => {}
            Outcome::Made(_) => *self.lock_backup_problem() = None,
            Outcome::Failed(problem) => *self.lock_backup_problem() = Some(problem),
        }
    }

    /// Backs up the file of `kind` into the data folder now, whatever the age of the newest backup;
    /// refuses to go on when that fails. Nothing to do while the file doesn't exist.
    fn back_up_now(&self, kind: backup::Kind) -> Result<()> {
        if !self.data_dir.join(kind.file()).exists() {
            return Ok(());
        }
        match backup::make(&self.data_dir, None, kind, (self.clock)()) {
            Outcome::Failed(problem) => Err(Error::Match(format!(
                "{problem} matchduck changed nothing. Make sure it may write to its data folder, then try again."
            ))),
            Outcome::NotDue | Outcome::Made(_) => Ok(()),
        }
    }

    fn lock_backup_problem(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.backup_problem
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn list_backups(&self) -> Vec<Backup> {
        backup::list(&self.data_dir)
    }

    /// Puts a backup in place of its file, under the database's lock, and mirrors a restored
    /// `fill.json` into the tables of every customer that has a run, or settles the
    /// differences of a restored `reference.json` again.
    pub fn restore_backup(&self, name: &str) -> Result<Vec<Backup>> {
        self.database.with_connection(Access::Write, |connection| {
            let (kind, bytes) = backup::read_backup(&self.data_dir, name)?;
            let path = self.data_dir.join(kind.file());
            let mut pending = json_file::Replacement::default();
            let result = in_transaction(connection, || {
                match kind {
                    backup::Kind::Fill => {
                        let store: FillStore = serde_json::from_slice(&bytes).map_err(Error::Serialize)?;
                        let ran = fill::customers_with_run(connection)?;
                        for definition in &store.customers {
                            if ran.iter().any(|customer| customer.eq_ignore_ascii_case(&definition.name)) {
                                fill::mirror_decisions_in_transaction(connection, definition)?;
                            }
                        }
                    }
                    backup::Kind::Reference => {
                        let store: ReferenceStore = serde_json::from_slice(&bytes).map_err(Error::Serialize)?;
                        reference::remove_missing_in_transaction(connection, &store)?;
                    }
                }
                pending.replace(&path, || backup::install(&path, &bytes, (self.clock)()))
            });
            pending.finish(result)
        })?;
        Ok(self.list_backups())
    }

    fn set_backup_folder(&self, folder: Option<PathBuf>) -> Result<()> {
        let folder = folder.filter(|folder| !folder.as_os_str().is_empty());
        if let Some(folder) = &folder {
            if !folder.is_absolute() {
                return Err(Error::Match(format!(
                    "{} isn't a full path. Choose the backup folder with its drive or share, such as \\\\server\\share\\matchduck.",
                    folder.display()
                )));
            }
        }
        let settings_file = self.data_dir.join(SETTINGS_FILE);
        let mut settings: Settings = json_file::load(&settings_file)?;
        settings.backup_folder = folder;
        json_file::save(&settings_file, &settings)
    }

    fn status(&self) -> Result<Status> {
        // An in-memory connection, so the status shows even while another tool locks the file.
        let duckdb_version = Connection::open_in_memory()?.version()?;
        let mcp_token = match self.mcp_url {
            Some(_) => Some(self.mcp_token()?),
            None => None,
        };
        let backup_folder = json_file::load::<Settings>(&self.data_dir.join(SETTINGS_FILE))
            .ok()
            .and_then(|settings| settings.backup_folder);
        Ok(Status {
            duckdb_version,
            data_dir: self.data_dir.clone(),
            database_file: self.database.path().to_path_buf(),
            share_database: self.database.is_shared(),
            mcp_url: self.mcp_url.clone(),
            mcp_token,
            backup_folder,
            last_backup_at: backup::last_backup_at(&self.data_dir),
            backup_problem: self.lock_backup_problem().clone(),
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

    /// A decision or an assessment without its time, after checking that it has one.
    fn untimed(value: &Value) -> Value {
        let mut value = value.clone();
        let at = value.as_object_mut().and_then(|object| object.remove("at"));
        let at = at.as_ref().and_then(Value::as_str).unwrap_or_default();
        assert!(chrono::NaiveDateTime::parse_from_str(at, backup::TIME_FORMAT).is_ok(), "{at:?}");
        value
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

        assert!(session.save_as_table("Adresse", "SELECT * FROM missing_table").is_err());
        assert!(session.list_relations().unwrap().relations[0].has_key);
        fs::create_dir(dir.join("relations.json.tmp")).unwrap();
        assert!(session.change_relations(|store| store.relations.clear()).is_err());
        assert!(session.list_relations().unwrap().relations[0].has_key);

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
    fn reference_commands_keep_sources_in_reference_json_and_rows_after_a_table_is_deleted() {
        let dir = scratch_dir("reference");
        let session = Session::open(dir.clone()).unwrap();
        assert_eq!(
            session.handle("referenceOverview", json!(null)).unwrap(),
            json!({ "sources": [], "numbers": { "total": 0, "confirmed": 0, "single": 0, "disputed": 0 }, "issues": [] })
        );
        session
            .query(
                "CREATE TABLE sharc_kino AS SELECT * FROM (VALUES (1, 'Scala', 'Warendorf', '1004'), (2, 'Rex', 'Bonn', '12a')) \
                 t(\"Kino ID\", \"Kino Name\", Stadt, \"FFA ID\")",
            )
            .unwrap();
        let suggested = session
            .handle("suggestTheaterSource", json!({ "table": "SHARC_KINO" }))
            .unwrap();
        assert_eq!(
            suggested,
            json!({ "kind": "flat", "table": "sharc_kino", "columns": { "id": "Kino ID", "name": "Kino Name",
                    "ffa": "FFA ID", "street": null, "postalCode": null, "city": "Stadt" } })
        );

        let overview = session
            .handle(
                "setReferenceSource",
                json!({ "source": { "name": "SHARC", "tables": [suggested.clone()] } }),
            )
            .unwrap();

        assert_eq!(overview["sources"][0]["withNumber"], json!(1));
        assert_eq!(overview["numbers"]["single"], json!(1));
        assert_eq!(overview["issues"][0]["kind"], json!("invalidNumber"));
        assert_eq!(overview["issues"][0]["a"]["ffa"], json!("12a"));
        assert_eq!(overview["issues"][0]["b"], json!(null));
        let saved = fs::read_to_string(dir.join(REFERENCE_FILE)).unwrap();
        assert!(saved.contains("\"kind\": \"flat\""), "{saved}");

        session
            .handle("deleteTable", json!({ "table": "sharc_kino" }))
            .unwrap();
        let rebuilt = session.handle("rebuildReference", json!({})).unwrap();
        assert_eq!(rebuilt["sources"][0]["missingTables"], json!(["sharc_kino"]));
        assert_eq!(rebuilt["sources"][0]["withNumber"], json!(1));
        assert!(rebuilt["sources"][0]["loadedAt"].is_string());
        let error = session
            .handle("setReferenceSource", json!({ "source": { "name": "SHARC", "tables": [suggested] } }))
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "The table sharc_kino doesn't exist. Import it, or choose another table."
        );

        let removed = session
            .handle("removeReferenceSource", json!({ "name": "sharc" }))
            .unwrap();
        assert_eq!(removed["sources"], json!([]));
        assert_eq!(removed["issues"], json!([]));
        assert_eq!(
            session.query("SELECT count(*) FROM ffa_reference").unwrap().rows,
            vec![vec![json!(0)]]
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn fill_commands_keep_decisions_in_fill_json_across_a_run_with_a_changed_source() {
        let dir = scratch_dir("fill");
        let session = Session::open(dir.clone()).unwrap();
        assert_eq!(session.handle("fillOverview", json!(null)).unwrap(), json!([]));
        session
            .query(
                "CREATE TABLE sharc_kino AS SELECT * FROM (VALUES (1, 'Scala', 'Klosterstr. 5', 'Warendorf', '1004'), \
                     (2, 'EM', 'Bolzstr. 4', 'Stuttgart', '2001')) t(\"Kino ID\", \"Kino Name\", \"Straße\", Stadt, \"FFA ID\")",
            )
            .unwrap();
        session
            .query(
                "CREATE TABLE kunde AS SELECT * FROM (VALUES ('1', 'Scala-Studio', 'Klosterstraße 5', 'Warendorf', '0'), \
                     ('2', 'Atelier', 'Bolzstr. 4', 'Stuttgart', '0')) t(TheaterID, Theater, Strasse, Ort, FFANr)",
            )
            .unwrap();
        let reference = session
            .handle("suggestTheaterSource", json!({ "table": "sharc_kino" }))
            .unwrap();
        session
            .handle("setReferenceSource", json!({ "source": { "name": "SHARC", "tables": [reference] } }))
            .unwrap();
        let source = session
            .handle("suggestTheaterSource", json!({ "table": "kunde" }))
            .unwrap();

        let ran = session
            .handle("runFill", json!({ "customer": "Kunde", "source": source }))
            .unwrap();
        assert_eq!(ran["counts"]["auto"], json!(1));
        assert_eq!(ran["check"], json!({ "known": 0, "correct": 0, "wrong": 0, "undecided": 0 }));
        let decided = session
            .handle(
                "decideFill",
                json!({ "customer": "kunde", "theaterId": "2", "decision": { "kind": "accept", "ffaNr": 2002 } }),
            )
            .unwrap();
        assert_eq!(
            untimed(&decided["row"]["decision"]),
            json!({ "kind": "accept", "ffaNr": 2002, "by": "person", "note": null, "confirmed": true })
        );
        assert_eq!(decided["row"]["assessment"], json!(null));
        assert_eq!(decided["row"]["candidates"][0]["verdict"], json!("sameAddress"));
        assert_eq!(decided["customer"]["counts"]["toFill"], json!(2));

        session
            .query("CREATE TABLE kunde_neu AS SELECT * FROM kunde")
            .unwrap();
        let mut changed = source.clone();
        changed["table"] = json!("kunde_neu");
        let rerun = session
            .handle("runFill", json!({ "customer": "KUNDE", "source": changed }))
            .unwrap();

        assert_eq!(rerun["source"]["table"], json!("kunde_neu"));
        assert_eq!(rerun["counts"]["accepted"], json!(1));
        let saved: Value =
            serde_json::from_str(&fs::read_to_string(dir.join(FILL_FILE)).unwrap()).unwrap();
        assert_eq!(saved["customers"].as_array().unwrap().len(), 1);
        assert_eq!(saved["customers"][0]["decisions"].as_object().unwrap().len(), 1);
        assert_eq!(
            untimed(&saved["customers"][0]["decisions"]["2"]),
            json!({ "kind": "accept", "ffaNr": 2002, "by": "person", "note": null, "confirmed": true })
        );
        assert_eq!(saved["customers"][0]["assessments"], json!({}));
        let review = session
            .handle("fillRows", json!({ "customer": "kunde", "status": "review" }))
            .unwrap();
        assert_eq!(review[0]["theaterId"], json!("2"));
        assert_eq!(review[0]["decision"]["ffaNr"], json!(2002));
        assert_eq!(
            session
                .query("SELECT theater_id, ffa_nr, origin FROM matchduck_fill_result")
                .unwrap()
                .rows,
            vec![
                vec![json!("1"), json!(1004), json!("auto")],
                vec![json!("2"), json!(2002), json!("manual")],
            ]
        );

        let preview = session
            .handle(
                "previewFillScript",
                json!({ "customer": "kunde", "target": { "table": "Kino", "ffaColumn": "FFA" } }),
            )
            .unwrap();
        let script = preview["script"].as_str().unwrap();
        assert!(script.contains("UPDATE [Kino] SET [FFA] = 2002\r\n WHERE [TheaterID] = 2 AND ([FFA] = 0 OR [FFA] IS NULL)"), "{script}");
        let exported = session
            .handle("exportFill", json!({ "customer": "kunde", "directory": dir }))
            .unwrap();
        assert_eq!(
            [&exported["filled"], &exported["differs"], &exported["reviewOpen"], &exported["rejected"], &exported["noMatch"]],
            [&json!(2), &json!(0), &json!(0), &json!(0), &json!(0)]
        );
        for key in ["script", "undoScript", "report"] {
            assert!(Path::new(exported[key].as_str().unwrap()).is_file(), "{key}");
        }

        let removed = session
            .handle("removeFillCustomer", json!({ "customer": "kunde" }))
            .unwrap();
        assert_eq!(removed, json!([]));
        assert_eq!(
            session.query("SELECT count(*) FROM matchduck_fill_decisions").unwrap().rows,
            vec![vec![json!(0)]]
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_assistants_decisions_count_at_once_and_a_person_confirms_or_replaces_them() {
        let dir = scratch_dir("assistant");
        let session = Session::open(dir.clone()).unwrap();
        session
            .query(
                "CREATE TABLE ref_kino AS SELECT * FROM (VALUES (1, 'Orbit', 'Lindenallee 4', 'Musterstadt', '4101'), \
                     (2, 'Sternlicht', 'Gartenweg 7', 'Neudorf', '4201')) \
                 t(\"Kino ID\", \"Kino Name\", \"Straße\", Stadt, \"FFA ID\")",
            )
            .unwrap();
        session
            .query(
                "CREATE TABLE kunde AS SELECT * FROM (VALUES ('1', 'Kinowerk', 'Lindenallee 4', 'Musterstadt', '0'), \
                     ('2', 'Sternlicht', 'Gartenweg 7', 'Neudorf', '4209')) t(TheaterID, Theater, Strasse, Ort, FFANr)",
            )
            .unwrap();
        let reference = session.handle("suggestTheaterSource", json!({ "table": "ref_kino" })).unwrap();
        session
            .handle("setReferenceSource", json!({ "source": { "name": "REF", "tables": [reference] } }))
            .unwrap();
        let source = session.handle("suggestTheaterSource", json!({ "table": "kunde" })).unwrap();
        let ran = session.handle("runFill", json!({ "customer": "Kunde", "source": source })).unwrap();
        assert_eq!([&ran["counts"]["review"], &ran["counts"]["differs"]], [&json!(1), &json!(1)]);

        let decided = session
            .assistant_decide_fill("kunde", "1", DecisionChange::Accept { ffa_nr: 4101 }, "Same address, the operator's name.")
            .unwrap();
        assert_eq!(decided.customer.counts.assistant_decisions, 1);
        assert_eq!(decided.customer.counts.to_fill_assistant, 1);
        let override_args = json!({"customer":"Kunde","theaterId":"1","decision":{"kind":"reject"}});
        let undo_args = json!({"customer":"Kunde","theaterId":"1","decision":null});
        session.handle("focusDecision", override_args.clone()).unwrap();
        let restored = session.handle("focusDecision", undo_args.clone()).unwrap();
        assert_eq!(restored["row"]["decision"], json!(decided.row.decision));
        assert!(session.handle("focusDecision", undo_args.clone()).is_err());
        session.handle("focusDecision", override_args).unwrap();
        session.decide_fill("Kunde", "1", DecisionChange::Clear).unwrap();
        assert!(session.handle("focusDecision", undo_args.clone()).is_err());
        session.handle("focusDecision", json!({"customer":"Kunde","theaterId":"1","decision":{"kind":"reject"}})).unwrap();
        let reopened = session.handle("focusDecision", undo_args).unwrap();
        assert!(reopened["row"]["decision"].is_null());
        session
            .assistant_decide_fill("kunde", "1", DecisionChange::Accept { ffa_nr: 4101 }, "Same address, the operator's name.")
            .unwrap();
        session
            .assistant_assess_fill("kunde", "2", Some(AssessmentVerdict::ReferenceRight), "The reference has it in two sources.")
            .unwrap();
        assert_eq!(
            session.query("SELECT theater_id, ffa_nr, origin FROM matchduck_fill_result").unwrap().rows,
            vec![vec![json!("1"), json!(4101), json!("assistant")]]
        );
        let saved: Value = serde_json::from_str(&fs::read_to_string(dir.join(FILL_FILE)).unwrap()).unwrap();
        assert_eq!(saved["customers"][0]["assessments"].as_object().unwrap().len(), 1);
        assert_eq!(
            untimed(&saved["customers"][0]["assessments"]["2"]),
            json!({ "verdict": "referenceRight", "note": "The reference has it in two sources.",
                    "by": "assistant", "confirmed": false })
        );

        let confirmed = session.handle("confirmFillDecisions", json!({ "customer": "kunde" })).unwrap();
        assert_eq!(
            [&confirmed["counts"]["assistantDecisions"], &confirmed["counts"]["assistantAssessments"], &confirmed["counts"]["assessed"]],
            [&json!(0), &json!(0), &json!(1)]
        );
        assert_eq!(
            session.query("SELECT origin FROM matchduck_fill_result").unwrap().rows,
            vec![vec![json!("manual")]]
        );

        let assessed = session
            .handle(
                "assessFillDifference",
                json!({ "customer": "kunde", "theaterId": "2", "assessment": { "verdict": "theaterRight" } }),
            )
            .unwrap();
        assert_eq!(
            untimed(&assessed["row"]["assessment"]),
            json!({ "verdict": "theaterRight", "note": null, "by": "person", "confirmed": true })
        );
        let cleared = session
            .handle("assessFillDifference", json!({ "customer": "kunde", "theaterId": "2", "assessment": null }))
            .unwrap();
        assert_eq!(cleared["row"]["assessment"], json!(null));
        assert_eq!(cleared["customer"]["counts"]["assessed"], json!(0));

        let replaced = session
            .handle("decideFill", json!({ "customer": "kunde", "theaterId": "1", "decision": { "kind": "reject" } }))
            .unwrap();
        assert_eq!(
            untimed(&replaced["row"]["decision"]),
            json!({ "kind": "reject", "by": "person", "note": null, "confirmed": true })
        );
        assert_eq!(replaced["customer"]["counts"]["toFill"], json!(0));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn fill_tables_of_the_first_version_are_brought_up_to_date_by_the_overview() {
        let dir = scratch_dir("upgrade");
        let session = Session::open(dir.clone()).unwrap();
        session
            .query(
                "CREATE TABLE matchduck_fill (customer VARCHAR NOT NULL, theater_id VARCHAR NOT NULL, name VARCHAR, \
                     street VARCHAR, postal_code VARCHAR, city VARCHAR, current_ffa INTEGER, status VARCHAR NOT NULL, \
                     reason VARCHAR, proposed_ffa INTEGER, number_in_use BOOLEAN NOT NULL, ran_at TIMESTAMP NOT NULL)",
            )
            .unwrap();
        session
            .query(
                "CREATE TABLE matchduck_fill_candidates (customer VARCHAR NOT NULL, theater_id VARCHAR NOT NULL, \
                     rank INTEGER NOT NULL, ffa_nr INTEGER NOT NULL, verdict VARCHAR NOT NULL, score DOUBLE NOT NULL, \
                     number_status VARCHAR NOT NULL, ref_source VARCHAR, ref_id VARCHAR, ref_name VARCHAR, \
                     ref_street VARCHAR, ref_postal_code VARCHAR, ref_city VARCHAR)",
            )
            .unwrap();
        session
            .query(
                "CREATE TABLE matchduck_fill_decisions (customer VARCHAR NOT NULL, theater_id VARCHAR NOT NULL, \
                     kind VARCHAR NOT NULL, ffa_nr INTEGER)",
            )
            .unwrap();
        session
            .query("INSERT INTO matchduck_fill_decisions VALUES ('Kunde', '7', 'accept', 4101)")
            .unwrap();
        session
            .query(
                "CREATE TABLE matchduck_fill_runs (customer VARCHAR NOT NULL, source_table VARCHAR NOT NULL, \
                     ran_at TIMESTAMP NOT NULL, known BIGINT NOT NULL, correct BIGINT NOT NULL, wrong BIGINT NOT NULL, \
                     undecided BIGINT NOT NULL)",
            )
            .unwrap();

        session.handle("fillOverview", json!(null)).unwrap();

        assert_eq!(
            session
                .query("SELECT theater_id, decided_by, note, confirmed FROM matchduck_fill_decisions")
                .unwrap()
                .rows,
            vec![vec![json!("7"), json!("person"), json!(null), json!(true)]]
        );
        assert_eq!(
            session.query("SELECT count(*) FROM matchduck_fill_assessments").unwrap().rows,
            vec![vec![json!(0)]]
        );
        fs::remove_dir_all(dir).ok();
    }

    /// A session whose clock the test sets, starting at 14:00 on 2026-12-11.
    fn clocked_session(dir: &Path) -> (Session, std::sync::Arc<Mutex<DateTime<Utc>>>) {
        use chrono::TimeZone;
        let clock = std::sync::Arc::new(Mutex::new(Utc.with_ymd_and_hms(2026, 12, 11, 14, 0, 0).unwrap()));
        let time = clock.clone();
        let session = Session::open(dir.to_path_buf()).unwrap().with_clock(move || *time.lock().unwrap());
        (session, clock)
    }

    fn set_minute(clock: &Mutex<DateTime<Utc>>, minute: u32) {
        use chrono::Timelike;
        let now = *clock.lock().unwrap();
        *clock.lock().unwrap() = now.with_minute(minute).unwrap();
    }

    /// Runs the fill for a customer `Kunde` with an automatic fill for theater 1 and theater 2 in the review.
    fn run_kunde(session: &Session) {
        session
            .query(
                "CREATE TABLE sharc_kino AS SELECT * FROM (VALUES (1, 'Scala', 'Klosterstr. 5', 'Warendorf', '1004'), \
                     (2, 'EM', 'Bolzstr. 4', 'Stuttgart', '2001')) t(\"Kino ID\", \"Kino Name\", \"Straße\", Stadt, \"FFA ID\")",
            )
            .unwrap();
        session
            .query(
                "CREATE TABLE kunde AS SELECT * FROM (VALUES ('1', 'Scala-Studio', 'Klosterstraße 5', 'Warendorf', '0'), \
                     ('2', 'Atelier', 'Bolzstr. 4', 'Stuttgart', '0')) t(TheaterID, Theater, Strasse, Ort, FFANr)",
            )
            .unwrap();
        let reference = session.handle("suggestTheaterSource", json!({ "table": "sharc_kino" })).unwrap();
        session
            .handle("setReferenceSource", json!({ "source": { "name": "SHARC", "tables": [reference] } }))
            .unwrap();
        let source = session.handle("suggestTheaterSource", json!({ "table": "kunde" })).unwrap();
        session.handle("runFill", json!({ "customer": "Kunde", "source": source })).unwrap();
    }

    fn decide(session: &Session, theater_id: &str, decision: Value) {
        session
            .handle("decideFill", json!({ "customer": "kunde", "theaterId": theater_id, "decision": decision }))
            .unwrap();
    }

    fn fill_result(session: &Session) -> Vec<Vec<Value>> {
        session
            .query("SELECT theater_id, ffa_nr, origin FROM matchduck_fill_result")
            .unwrap()
            .rows
    }

    #[test]
    fn failed_commit_restores_original_bytes_or_removes_a_new_file() {
        let dir = scratch_dir("commit-conflict");
        let session = Session::open(dir.clone()).unwrap();
        let db = Connection::open_in_memory().unwrap();
        let other = db.try_clone().unwrap();
        db.execute_batch("CREATE TABLE ids (id INTEGER PRIMARY KEY)").unwrap();
        let path = dir.join("test.json");
        for id in [1, 2] {
            if id == 2 {
                fs::write(&path, b"{  }").unwrap();
            }
            let insert = format!("INSERT INTO ids VALUES ({id})");
            let result = session.save_file_transaction(&db, &path, &json!({"id": id}), || {
                db.execute_batch(&insert)?;
                // Both inserts succeed. The uniqueness conflict surfaces only at COMMIT.
                other.execute_batch(&insert).unwrap();
                Ok(())
            });
            assert!(result.unwrap_err().to_string().to_lowercase().contains("commit"));
            if id == 1 {
                assert!(!path.exists());
            } else {
                assert_eq!(fs::read(&path).unwrap(), b"{  }");
            }
        }
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn failed_mirror_preserves_the_saved_decision_and_the_result() {
        let dir = scratch_dir("mirror-failure");
        let session = Session::open(dir.clone()).unwrap();
        run_kunde(&session);
        decide(&session, "2", json!({ "kind": "accept", "ffaNr": 2002 }));
        let original = fs::read(dir.join(FILL_FILE)).unwrap();
        let rows = fill_result(&session);
        session.query("CREATE UNIQUE INDEX one_per_customer ON matchduck_fill_decisions(customer)").unwrap();
        assert!(session.decide_fill("Kunde", "1", DecisionChange::Reject).is_err());
        assert_eq!(fs::read(dir.join(FILL_FILE)).unwrap(), original);
        assert_eq!(fill_result(&session), rows);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn failed_saves_roll_back_removal_decisions_and_backup_restore() {
        let dir = scratch_dir("blocked-save");
        let (session, _) = clocked_session(&dir);
        run_kunde(&session);
        decide(&session, "2", json!({ "kind": "accept", "ffaNr": 2002 }));
        let original = fs::read(dir.join(FILL_FILE)).unwrap();
        let rows = fill_result(&session);
        fs::create_dir(dir.join("fill.json.tmp")).unwrap();
        assert!(session.remove_fill_customer("Kunde").is_err());
        assert!(session.decide_fill("Kunde", "2", DecisionChange::Clear).is_err());
        assert!(session.restore_backup("fill_2026-12-11_140000.json").is_err());
        assert_eq!(fs::read(dir.join(FILL_FILE)).unwrap(), original);
        assert_eq!(fill_result(&session), rows);
        fs::create_dir(dir.join("reference.json.tmp")).unwrap();
        assert!(session.remove_reference_source("SHARC").is_err());
        assert_eq!(session.reference_overview().unwrap().numbers.total, 2);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn empty_reloads_preserve_nonempty_runs_and_sources() {
        let dir = scratch_dir("empty-reload");
        let session = Session::open(dir.clone()).unwrap();
        run_kunde(&session);
        let source = session.suggest_theater_source("kunde").unwrap();
        session.query("DELETE FROM kunde").unwrap();
        assert!(session.run_fill("Kunde", source).is_err());
        assert_eq!(session.query("SELECT count(*) FROM matchduck_fill").unwrap().rows, vec![vec![json!(2)]]);
        session.query("DELETE FROM sharc_kino").unwrap();
        assert!(session.rebuild_reference().is_err());
        assert_eq!(session.reference_overview().unwrap().numbers.total, 2);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn failed_run_leaves_no_customer_or_backup() {
        let dir = scratch_dir("empty-reference");
        let session = Session::open(dir.clone()).unwrap();
        session.query("CREATE TABLE kunde AS SELECT 1 TheaterID, 'Scala' Theater, 'A' Strasse, 'B' Ort, 0 FFANr").unwrap();
        let source = session.suggest_theater_source("kunde").unwrap();
        assert!(session.run_fill("Unknown", source).is_err());
        assert!(!dir.join(FILL_FILE).exists());
        assert!(session.list_backups().is_empty());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn decisions_are_backed_up_every_ten_minutes_and_a_broken_fill_json_comes_back_from_a_backup() {
        let dir = scratch_dir("backups");
        let (session, clock) = clocked_session(&dir);
        run_kunde(&session);
        set_minute(&clock, 5);
        decide(&session, "2", json!({ "kind": "accept", "ffaNr": 2002 }));
        set_minute(&clock, 9);
        decide(&session, "1", json!({ "kind": "reject" }));
        assert_eq!(fs::read_dir(dir.join(backup::FOLDER)).unwrap().count(), 2);
        set_minute(&clock, 11);
        decide(&session, "1", json!({ "kind": "reject" }));

        let backups = session.handle("listBackups", json!({})).unwrap();
        assert_eq!(
            backups,
            json!([
                { "name": "fill_2026-12-11_141100.json", "kind": "fill", "savedAt": "2026-12-11T14:11:00Z",
                  "customers": 1, "decisions": 2 },
                { "name": "fill_2026-12-11_140000.json", "kind": "fill", "savedAt": "2026-12-11T14:00:00Z",
                  "customers": 1, "decisions": 0 },
                { "name": "reference_2026-12-11_140000.json", "kind": "reference", "savedAt": "2026-12-11T14:00:00Z",
                  "customers": 1, "decisions": 0 },
            ])
        );
        let status = session.handle("status", json!({})).unwrap();
        assert_eq!(
            [&status["lastBackupAt"], &status["backupProblem"], &status["backupFolder"]],
            [&json!("2026-12-11T14:11:00Z"), &json!(null), &json!(null)]
        );

        set_minute(&clock, 12);
        decide(&session, "1", json!({ "kind": "clear" }));
        decide(&session, "2", json!({ "kind": "clear" }));
        assert_eq!(fill_result(&session), vec![vec![json!("1"), json!(1004), json!("auto")]]);
        let text = fs::read_to_string(dir.join(FILL_FILE)).unwrap();
        let truncated = &text[..text.len() / 2];
        fs::write(dir.join(FILL_FILE), truncated).unwrap();

        let error = session.handle("fillOverview", json!(null)).unwrap_err().to_string();
        assert!(
            error.ends_with(
                "The newest backup is fill_2026-12-11_141100.json, saved on 2026-12-11 at 14:11:00 UTC. Restore it to \
                 go on; matchduck keeps the broken file next to it."
            ),
            "{error}"
        );
        assert_eq!(
            session.handle("restoreBackup", json!({ "name": "../fill.json" })).unwrap_err().to_string(),
            "../fill.json isn't the name of a backup. Choose a backup from the list, such as \
             fill_2026-12-11_143205.json."
        );
        set_minute(&clock, 13);
        let listed = session.handle("restoreBackup", json!({ "name": "fill_2026-12-11_141100.json" })).unwrap();

        assert_eq!(listed, backups);
        assert_eq!(fs::read_to_string(dir.join("fill.json.broken-2026-12-11_141300")).unwrap(), truncated);
        assert_eq!(fill_result(&session), vec![vec![json!("2"), json!(2002), json!("manual")]]);
        let overview = session.handle("fillOverview", json!(null)).unwrap();
        assert_eq!([&overview[0]["counts"]["accepted"], &overview[0]["counts"]["rejected"]], [&json!(1), &json!(1)]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_missing_second_backup_folder_is_reported_and_the_decision_is_saved() {
        let dir = scratch_dir("second-folder");
        let (session, clock) = clocked_session(&dir);
        let share = dir.join("share");
        assert_eq!(
            session.handle("setBackupFolder", json!({ "folder": "share" })).unwrap_err().to_string(),
            "share isn't a full path. Choose the backup folder with its drive or share, such as \
             \\\\server\\share\\matchduck."
        );
        let status = session.handle("setBackupFolder", json!({ "folder": share })).unwrap();
        assert_eq!(status["backupFolder"], json!(share));

        run_kunde(&session);
        decide(&session, "2", json!({ "kind": "accept", "ffaNr": 2002 }));

        let saved: Value = serde_json::from_str(&fs::read_to_string(dir.join(FILL_FILE)).unwrap()).unwrap();
        assert_eq!(saved["customers"][0]["decisions"]["2"]["ffaNr"], json!(2002));
        let status = session.handle("status", json!({})).unwrap();
        assert_eq!(
            status["backupProblem"],
            json!(format!("The backup to {} failed at 14:00 UTC: the folder isn't there.", share.display()))
        );
        assert_eq!(status["lastBackupAt"], json!("2026-12-11T14:00:00Z"));

        fs::create_dir_all(&share).unwrap();
        set_minute(&clock, 11);
        decide(&session, "1", json!({ "kind": "reject" }));
        assert_eq!(session.handle("status", json!({})).unwrap()["backupProblem"], json!(null));
        assert!(share.join("fill_2026-12-11_141100.json").is_file());
        session.handle("setBackupFolder", json!({ "folder": null })).unwrap();
        assert_eq!(session.handle("status", json!({})).unwrap()["backupFolder"], json!(null));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn every_export_writes_the_decisions_file_and_it_brings_the_decisions_back() {
        let dir = scratch_dir("decisions-file");
        let (session, _clock) = clocked_session(&dir);
        run_kunde(&session);
        decide(&session, "2", json!({ "kind": "accept", "ffaNr": 2002 }));
        let export = dir.join("export");
        fs::create_dir_all(&export).unwrap();

        let exported = session.handle("exportFill", json!({ "customer": "kunde", "directory": export })).unwrap();

        let decisions_file = PathBuf::from(exported["decisions"].as_str().unwrap());
        let mut names: Vec<String> = fs::read_dir(&export)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names.len(), 5, "{names:?}");
        assert_eq!(decisions_file.parent(), Some(export.as_path()));
        let stem = names[0].strip_suffix(".sql").unwrap();
        assert!(stem.starts_with("Kunde_ffa_fill_"), "{stem}");
        let suffixes: Vec<&str> = names.iter().map(|name| name.strip_prefix(stem).unwrap()).collect();
        assert_eq!(suffixes, [".sql", "_conflicts.csv", "_decisions.json", "_report.csv", "_undo.sql"]);
        let saved = session.handle("saveDecisions", json!({ "customer": "kunde", "directory": dir })).unwrap();
        assert_eq!(
            saved,
            json!({ "file": dir.join("Kunde_decisions_2026-12-11.json"), "decisions": 1, "assessments": 0 })
        );

        decide(&session, "2", json!({ "kind": "clear" }));
        let report = session.handle("loadDecisions", json!({ "file": decisions_file, "mode": "fileWins" })).unwrap();

        assert_eq!(report["decisions"], json!({ "inFile": 1, "new": 1, "same": 0, "conflicts": 0, "skipped": 0 }));
        assert_eq!(
            [&report["customer"], &report["mode"], &report["warnings"], &report["resultDifferences"]],
            [&json!("Kunde"), &json!("fileWins"), &json!([]), &json!([])]
        );
        assert_eq!(report["customerSummary"]["counts"]["accepted"], json!(1));
        assert_eq!(
            fill_result(&session),
            vec![vec![json!("1"), json!(1004), json!("auto")], vec![json!("2"), json!(2002), json!("manual")]]
        );
        let saved: Value = serde_json::from_str(&fs::read_to_string(dir.join(FILL_FILE)).unwrap()).unwrap();
        assert_eq!(saved["customers"][0]["decisions"]["2"]["ffaNr"], json!(2002));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn loading_decisions_backs_up_the_decisions_here_first_whatever_the_age_of_the_last_backup() {
        let dir = scratch_dir("load-backup");
        let (session, clock) = clocked_session(&dir);
        run_kunde(&session);
        decide(&session, "2", json!({ "kind": "accept", "ffaNr": 2002 }));
        let saved = session.handle("saveDecisions", json!({ "customer": "kunde", "directory": dir })).unwrap();
        set_minute(&clock, 3);
        decide(&session, "2", json!({ "kind": "reject" }));
        set_minute(&clock, 4);

        let report = session.handle("loadDecisions", json!({ "file": saved["file"], "mode": "fileWins" })).unwrap();

        assert_eq!(report["decisions"]["conflicts"], json!(1));
        let backup = dir.join(backup::FOLDER).join("fill_2026-12-11_140400.json");
        let kept: Value = serde_json::from_str(&fs::read_to_string(backup).unwrap()).unwrap();
        assert_eq!(kept["customers"][0]["decisions"]["2"]["kind"], json!("reject"));
        let now: Value = serde_json::from_str(&fs::read_to_string(dir.join(FILL_FILE)).unwrap()).unwrap();
        assert_eq!(now["customers"][0]["decisions"]["2"]["kind"], json!("accept"));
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

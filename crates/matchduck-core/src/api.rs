//! The one command surface of the app. The Tauri shell and the dev server both
//! forward `(command, JSON args)` here, so the UI talks to the same code either way.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use duckdb::Connection;
use duckdb::types::Value as DuckValue;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::{Catalog, quote_identifier};
use crate::database::{self, Access, Database};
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
use crate::mask::{self, Masker};
use crate::matching::{self, MatchSpec};
use crate::matrix::{self, CustomerSource, CustomerSummary, MatrixOverview};
use crate::reference::{
    self, IssueAssessmentChange, IssueVerdict, ReferenceIssue, ReferenceOverview, ReferenceSource, ReferenceStore,
};
use crate::reference_details::{self, IssueDetails};
use crate::relations::{self, Relation, RelationStore, RelationsOverview};
use crate::result_json;
use crate::settings::Settings;
use crate::tables::{self, TableInfo};
use crate::theater_source::{self, TheaterSource};

/// Larger results are cut off, so one careless `SELECT *` can't flood the webview or the MCP client.
pub const ROW_LIMIT: usize = 1000;
const MCP_TOKEN_FILE: &str = "mcp-token";
const DATABASE_FILE: &str = "matchduck.duckdb";
const SETTINGS_FILE: &str = "settings.json";
const RELATIONS_FILE: &str = "relations.json";
const REFERENCE_FILE: &str = "reference.json";
const FILL_FILE: &str = "fill.json";
const KNOWLEDGE_FILE: &str = "knowledge.json";
/// The key of the tokens that stand for FFA numbers; see [`crate::mask`].
const MASK_KEY_FILE: &str = "mask-key";
/// The copy of the database that the assistant queries while the numbers are hidden.
const MASKED_COPY_FILE: &str = "claude-copy.duckdb";

pub struct Session {
    database: Database,
    data_dir: PathBuf,
    mcp_url: Option<String>,
    /// What the masked copy was built from; None before the first build. The lock also builds
    /// and reads the copy one command at a time.
    masked_copy: Mutex<Option<String>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    duckdb_version: String,
    data_dir: PathBuf,
    database_file: PathBuf,
    share_database: bool,
    hide_ffa_numbers: bool,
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
struct HideArgs {
    hide: bool,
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
            masked_copy: Mutex::new(None),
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
        self.secret(MCP_TOKEN_FILE)
    }

    /// A random text in `file` of the data folder, generated and saved on first use.
    fn secret(&self, file: &str) -> Result<String> {
        let path = self.data_dir.join(file);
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
            "setHideFfaNumbers" => {
                let args: HideArgs = parse(command, args)?;
                self.set_hide_ffa_numbers(args.hide)?;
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

    /// The masker while the user hides the FFA numbers from the assistant, else None.
    pub fn masker(&self) -> Result<Option<Masker>> {
        let settings: Settings = json_file::load(&self.data_dir.join(SETTINGS_FILE))?;
        if !settings.hide_ffa_numbers {
            return Ok(None);
        }
        let references: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
        let fill: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
        let sources = references
            .sources
            .iter()
            .flat_map(|source| source.tables.iter())
            .chain(fill.customers.iter().map(|customer| &customer.source));
        let columns = sources.filter_map(|source| match source {
            TheaterSource::Flat { table, columns } => Some((table.clone(), columns.ffa.clone())),
            TheaterSource::Vs { .. } => None,
        });
        Ok(Some(Masker::new(&self.secret(MASK_KEY_FILE)?, columns)))
    }

    /// Runs a query of the assistant while the numbers are hidden: on a copy of the database
    /// with tokens in place of the numbers, which is built again when the database changed.
    /// The copy is read-only and its connection reads no file, so no statement reaches a number.
    pub fn masked_query(&self, masker: &Masker, sql: &str) -> Result<QueryResult> {
        let path = self.data_dir.join(MASKED_COPY_FILE);
        let mut built = self.masked_copy.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let stamp = self.masked_copy_stamp(masker);
        if built.as_deref() != Some(stamp.as_str()) || !path.exists() {
            *built = None;
            self.database
                .with_connection(Access::Read, |connection| mask::build_copy(connection, &path, masker))?;
            *built = Some(stamp);
        }
        let connection = mask::open_copy(&path)?;
        run_query(&connection, sql).map_err(|error| {
            if database::is_read_only_rejection(&error) {
                Error::Match(
                    "The FFA numbers are hidden, so the query tool reads a copy of the database and can't change \
                     data. Record decisions with the fill and reference tools."
                        .to_owned(),
                )
            } else {
                error
            }
        })
    }

    /// Changes when the database file, the commands that wrote to it, or the masking change.
    fn masked_copy_stamp(&self, masker: &Masker) -> String {
        let file = |path: PathBuf| {
            fs::metadata(&path).ok().map(|meta| {
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |since| since.as_nanos());
                (meta.len(), modified)
            })
        };
        let database = self.database.path().to_path_buf();
        let mut wal = database.clone().into_os_string();
        wal.push(".wal");
        format!(
            "{:?} {:?} {} {}",
            file(database),
            file(PathBuf::from(wal)),
            self.database.writes(),
            masker.fingerprint()
        )
    }

    /// Every value that an FFA column holds, to turn the assistant's tokens back into numbers.
    pub fn known_ffa_values(&self, masker: &Masker) -> Result<Vec<String>> {
        self.database
            .with_connection(Access::Read, |connection| mask::known_values(connection, masker))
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

    pub fn suggest_theater_source(&self, table: &str) -> Result<TheaterSource> {
        self.database.with_connection(Access::Read, |connection| {
            theater_source::suggest(&Catalog::read(connection)?, table)
        })
    }

    pub fn reference_overview(&self) -> Result<ReferenceOverview> {
        let store: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
        self.database.with_connection(Access::Read, |connection| {
            reference::overview(connection, &store)
        })
    }

    /// Checks the source's tables, saves `reference.json`, then reloads the source's rows
    /// and recomputes every issue and status.
    pub fn set_reference_source(&self, source: ReferenceSource) -> Result<ReferenceOverview> {
        let path = self.data_dir.join(REFERENCE_FILE);
        let mut store: ReferenceStore = json_file::load(&path)?;
        let name = source.name.trim().to_owned();
        let tables = source.tables.clone();
        store.set(source)?;
        self.database.with_connection(Access::Write, |connection| {
            let catalog = Catalog::read(connection)?;
            for table in &tables {
                table.select_sql(&catalog)?;
            }
            json_file::save(&path, &store)?;
            reference::load(connection, &store, Some(&name))?;
            reference::overview(connection, &store)
        })
    }

    pub fn remove_reference_source(&self, name: &str) -> Result<ReferenceOverview> {
        let path = self.data_dir.join(REFERENCE_FILE);
        let mut store: ReferenceStore = json_file::load(&path)?;
        store.remove(name);
        json_file::save(&path, &store)?;
        self.database.with_connection(Access::Write, |connection| {
            reference::remove_missing(connection, &store)?;
            reference::overview(connection, &store)
        })
    }

    /// Reloads every source whose tables exist, for use after importing a newer export.
    pub fn rebuild_reference(&self) -> Result<ReferenceOverview> {
        let store: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
        self.database.with_connection(Access::Write, |connection| {
            if store.sources.is_empty() {
                reference::remove_missing(connection, &store)?;
            } else {
                reference::load(connection, &store, None)?;
            }
            reference::overview(connection, &store)
        })
    }

    /// The notes in `knowledge.json`, which the assistant reads in its briefing.
    pub fn knowledge(&self) -> Result<KnowledgeStore> {
        json_file::load(&self.data_dir.join(KNOWLEDGE_FILE))
    }

    pub fn add_knowledge(&self, topic: &str, text: &str, by: DecidedBy) -> Result<KnowledgeEntry> {
        let path = self.data_dir.join(KNOWLEDGE_FILE);
        let mut store: KnowledgeStore = json_file::load(&path)?;
        let entry = store.add(topic, text, by)?;
        json_file::save(&path, &store)?;
        Ok(entry)
    }

    /// The details of one difference, for the Reference page and the MCP tool `reference_details`.
    pub fn reference_issue_details(&self, key: &str) -> Result<IssueDetails> {
        let store: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
        self.database.with_connection(Access::Read, |connection| {
            reference_details::details(connection, &store, key)
        })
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
        let path = self.data_dir.join(REFERENCE_FILE);
        let mut store: ReferenceStore = json_file::load(&path)?;
        self.database.with_connection(Access::Write, |connection| {
            change(connection, &mut store)?;
            json_file::save(&path, &store)?;
            reference::reassess(connection, &store)?;
            reference::overview(connection, &store)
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
        let path = self.data_dir.join(REFERENCE_FILE);
        let mut store: ReferenceStore = json_file::load(&path)?;
        let issue = self.database.with_connection(Access::Read, |connection| {
            reference::assistant_assess(connection, &mut store, key, verdict, note)
        })?;
        json_file::save(&path, &store)?;
        Ok(issue)
    }

    /// Empty before the first run; reading creates nothing, apart from bringing fill tables
    /// of an older version up to date.
    pub fn fill_overview(&self) -> Result<Vec<FillCustomer>> {
        let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
        self.upgrade_fill_tables()?;
        self.database
            .with_connection(Access::Read, |connection| fill::overview(connection, &store))
    }

    /// Checks the source's tables, saves the customer in `fill.json` (keeping its
    /// decisions), then runs the fill.
    pub fn run_fill(&self, customer: &str, source: TheaterSource) -> Result<FillCustomer> {
        let path = self.data_dir.join(FILL_FILE);
        let mut store: FillStore = json_file::load(&path)?;
        self.database.with_connection(Access::Write, |connection| {
            source.select_sql(&Catalog::read(connection)?)?;
            let definition = store.set(customer, source)?.clone();
            json_file::save(&path, &store)?;
            fill::run(connection, &definition)
        })
    }

    pub fn fill_rows(&self, customer: &str, status: Option<FillStatus>) -> Result<Vec<FillRow>> {
        self.database.with_connection(Access::Read, |connection| {
            fill::rows(connection, customer, status, ROW_LIMIT)
        })
    }

    /// The details of one theater of the last run, for the review and the MCP tool `fill_details`.
    pub fn fill_details(&self, customer: &str, theater_id: &str) -> Result<FillDetails> {
        let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
        let references: ReferenceStore = json_file::load(&self.data_dir.join(REFERENCE_FILE))?;
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Read, |connection| {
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
        let path = self.data_dir.join(FILL_FILE);
        let mut store: FillStore = json_file::load(&path)?;
        self.database.with_connection(Access::Write, |connection| {
            if fill::needs_upgrade(connection)? {
                fill::upgrade(connection)?;
            }
            let definition = fill::confirm(&mut store, customer, theater_ids)?;
            json_file::save(&path, &store)?;
            fill::mirror_decisions(connection, &definition)?;
            fill::customer_summary(connection, &definition)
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
        let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
        let index = store.position(customer).ok_or_else(|| fill::no_customer(customer))?;
        let name = store.customers[index].name.clone();
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Read, |connection| {
            fill::page(connection, &name, status, undecided_only, offset, limit)
        })
    }

    /// Applies a change to `fill.json` and saves it first, then mirrors the customer's
    /// decisions and assessments for the result view.
    fn change_fill_row(
        &self,
        theater_id: &str,
        change: impl FnOnce(&Connection, &mut FillStore) -> Result<FillDefinition>,
    ) -> Result<DecidedFill> {
        let path = self.data_dir.join(FILL_FILE);
        let mut store: FillStore = json_file::load(&path)?;
        self.database.with_connection(Access::Write, |connection| {
            if fill::needs_upgrade(connection)? {
                fill::upgrade(connection)?;
            }
            let definition = change(connection, &mut store)?;
            json_file::save(&path, &store)?;
            fill::mirror_decisions(connection, &definition)?;
            Ok(DecidedFill {
                row: fill::row(connection, &definition.name, theater_id)?,
                customer: fill::customer_summary(connection, &definition)?,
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
        let path = self.data_dir.join(FILL_FILE);
        let mut store: FillStore = json_file::load(&path)?;
        store.remove(customer);
        json_file::save(&path, &store)?;
        self.database.with_connection(Access::Write, |connection| {
            fill::remove_customer(connection, customer)?;
            fill::overview(connection, &store)
        })
    }

    /// The fill script as `exportFill` writes it, without the byte-order mark.
    pub fn preview_fill_script(&self, customer: &str, target: &ExportTarget) -> Result<String> {
        let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Read, |connection| {
            export::preview(connection, &store, customer, target)
        })
    }

    /// Writes the fill script, its undo script, and the report into `directory`.
    pub fn export_fill(&self, customer: &str, directory: &Path, target: &ExportTarget) -> Result<ExportResult> {
        let store: FillStore = json_file::load(&self.data_dir.join(FILL_FILE))?;
        self.upgrade_fill_tables()?;
        self.database.with_connection(Access::Read, |connection| {
            export::export(connection, &store, customer, directory, target)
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

    fn set_hide_ffa_numbers(&self, hide: bool) -> Result<()> {
        let settings_file = self.data_dir.join(SETTINGS_FILE);
        let mut settings: Settings = json_file::load(&settings_file)?;
        settings.hide_ffa_numbers = hide;
        json_file::save(&settings_file, &settings)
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
            hide_ffa_numbers: json_file::load::<Settings>(&self.data_dir.join(SETTINGS_FILE))?.hide_ffa_numbers,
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
            decided["row"]["decision"],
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
        assert_eq!(
            saved["customers"][0]["decisions"],
            json!({ "2": { "kind": "accept", "ffaNr": 2002, "by": "person", "note": null, "confirmed": true } })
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
        session
            .assistant_assess_fill("kunde", "2", Some(AssessmentVerdict::ReferenceRight), "The reference has it in two sources.")
            .unwrap();
        assert_eq!(
            session.query("SELECT theater_id, ffa_nr, origin FROM matchduck_fill_result").unwrap().rows,
            vec![vec![json!("1"), json!(4101), json!("assistant")]]
        );
        let saved: Value = serde_json::from_str(&fs::read_to_string(dir.join(FILL_FILE)).unwrap()).unwrap();
        assert_eq!(
            saved["customers"][0]["assessments"],
            json!({ "2": { "verdict": "referenceRight", "note": "The reference has it in two sources.",
                           "by": "assistant", "confirmed": false } })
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
            assessed["row"]["assessment"],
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
            replaced["row"]["decision"],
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

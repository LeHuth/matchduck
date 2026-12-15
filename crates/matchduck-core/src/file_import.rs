//! Imports CSV files, Excel workbooks, and T-SQL dumps as tables: one table per CSV file,
//! per sheet, and per dumped table, named after the source prefix, the file, and (in a
//! workbook or dump with several) the sheet or table, replacing a table of the same name.
//! DuckDB detects the delimiter, header, and column types of CSV files and sheets; a dump
//! brings its own types.

use std::path::{Path, PathBuf};

use calamine::{Reader, Xlsx, open_workbook};
use duckdb::Connection;
use serde::Serialize;

use crate::catalog::quote_identifier;
use crate::database::in_transaction;
use crate::error::{Error, Result};
use crate::sql_dump::{self, Literal};
use crate::relations::{self, Relation};

/// `rename_all` names the variants; `rename_all_fields` is what makes `text_columns` `textColumns`.
#[derive(Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "status"
)]
pub enum ImportOutcome {
    Imported {
        path: PathBuf,
        /// The workbook sheet, or the table of a dump with several; None otherwise.
        sheet: Option<String>,
        table: String,
        rows: u64,
        /// The text encoding a CSV file or dump was read with; None for workbooks.
        encoding: Option<Encoding>,
        /// Sheet columns kept as text because some of their values aren't numbers or dates.
        text_columns: Vec<String>,
    },
    Failed {
        path: PathBuf,
        sheet: Option<String>,
        error: String,
    },
}

#[derive(Clone, Copy, Serialize)]
pub enum Encoding {
    #[serde(rename = "UTF-8")]
    Utf8,
    /// Exports from Windows tools often come in Windows-1252, which agrees with Latin-1
    /// except for 0x80–0x9F (€, „, “ and a few more).
    #[serde(rename = "Latin-1")]
    Latin1,
    /// Only for dumps, and only with a byte-order mark.
    #[serde(rename = "UTF-16")]
    Utf16,
}

impl Encoding {
    fn duckdb_name(self) -> &'static str {
        match self {
            Encoding::Utf8 => "utf-8",
            Encoding::Latin1 => "latin-1",
            Encoding::Utf16 => "utf-16",
        }
    }
}

/// What an import would create, shown before it runs.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPlan {
    pub prefix: String,
    pub files: Vec<PlannedTable>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedTable {
    pub path: PathBuf,
    /// The workbook sheet, or the table of a dump with several; None otherwise.
    pub sheet: Option<String>,
    /// Empty when the file can't be imported; `error` then says why.
    pub table: String,
    pub error: Option<String>,
    /// A table of this name exists and would be replaced.
    pub replaces: bool,
    /// Another file or sheet of the same import gets the same table name; the later one wins.
    pub collides: bool,
}

/// One table to create: a CSV file, one sheet of a workbook, or one table of a dump.
struct Source {
    path: PathBuf,
    sheet: Option<String>,
    table: String,
    content: Content,
}

enum Content {
    Csv,
    Sheet(String),
    Dump {
        table: sql_dump::Table,
        encoding: Encoding,
    },
}

pub fn plan(paths: &[PathBuf], prefix: &str, existing_tables: &[String]) -> ImportPlan {
    let mut planned: Vec<PlannedTable> = Vec::new();
    for path in paths {
        match sources(path, prefix) {
            Ok(sources) => planned.extend(sources.into_iter().map(|source| {
                PlannedTable {
                    replaces: existing_tables
                        .iter()
                        .any(|existing| existing.eq_ignore_ascii_case(&source.table)),
                    path: source.path,
                    sheet: source.sheet,
                    table: source.table,
                    error: None,
                    collides: false,
                }
            })),
            Err(error) => planned.push(PlannedTable {
                path: path.clone(),
                sheet: None,
                table: String::new(),
                error: Some(error.to_string()),
                replaces: false,
                collides: false,
            }),
        }
    }
    let tables: Vec<String> = planned.iter().map(|table| table.table.clone()).collect();
    for table in &mut planned {
        table.collides = !table.table.is_empty()
            && tables
                .iter()
                .filter(|other| other.eq_ignore_ascii_case(&table.table))
                .count()
                > 1;
    }
    ImportPlan {
        prefix: prefix.to_owned(),
        files: planned,
    }
}

/// The name of the folder that holds all the files, as a prefix; None when they come from
/// different folders.
pub fn suggest_prefix(paths: &[PathBuf]) -> Option<String> {
    let mut folders = paths.iter().map(|path| path.parent());
    let first = folders.next()??;
    if folders.any(|folder| folder != Some(first)) {
        return None;
    }
    let name = sanitize_name(&first.file_name()?.to_string_lossy());
    (!name.is_empty()).then_some(name)
}

/// Imports every file and sheet on its own, so one broken source doesn't stop the others.
#[cfg(test)]
fn import_files(connection: &Connection, paths: &[PathBuf], prefix: &str) -> Vec<ImportOutcome> {
    import_with_relations(connection, paths, prefix, &[])
}

pub fn import_with_relations(
    connection: &Connection,
    paths: &[PathBuf],
    prefix: &str,
    relations: &[Relation],
) -> Vec<ImportOutcome> {
    let mut outcomes = Vec::new();
    for path in paths {
        let sources = match sources(path, prefix) {
            Ok(sources) => sources,
            Err(error) => {
                outcomes.push(ImportOutcome::Failed {
                    path: path.clone(),
                    sheet: None,
                    error: error.to_string(),
                });
                continue;
            }
        };
        for source in sources {
            outcomes.push(match import_source(connection, &source, relations) {
                Ok(imported) => ImportOutcome::Imported {
                    path: source.path,
                    sheet: source.sheet,
                    table: source.table,
                    rows: imported.rows,
                    encoding: imported.encoding,
                    text_columns: imported.text_columns,
                },
                Err(error) => ImportOutcome::Failed {
                    path: source.path,
                    sheet: source.sheet,
                    error: error.to_string(),
                },
            });
        }
    }
    outcomes
}

enum Format {
    Csv,
    Workbook,
    SqlDump,
}

/// By extension: `.xlsx` is a workbook, `.sql` a T-SQL dump, everything else is read as CSV.
fn format(path: &Path) -> Result<Format> {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase());
    match extension.as_deref() {
        Some("xlsx") => Ok(Format::Workbook),
        Some("sql") => Ok(Format::SqlDump),
        Some("xls") => Err(Error::UnsupportedFile(format!(
            "{} is in the old Excel format (.xls); save it as .xlsx and import that",
            path.display()
        ))),
        _ => Ok(Format::Csv),
    }
}

/// A CSV file is one source; a workbook is one source per sheet that isn't empty, and a
/// dump one per `CREATE TABLE`. A workbook or dump with a single one is named like a CSV
/// file, without the sheet or table.
fn sources(path: &Path, prefix: &str) -> Result<Vec<Source>> {
    match format(path)? {
        Format::Csv => Ok(vec![Source {
            path: path.to_path_buf(),
            sheet: None,
            table: table_name(path, None, prefix),
            content: Content::Csv,
        }]),
        Format::Workbook => {
            let sheets = sheets_with_cells(path)?;
            let named_by_sheet = sheets.len() > 1;
            Ok(sheets
                .into_iter()
                .map(|sheet| Source {
                    path: path.to_path_buf(),
                    table: table_name(path, named_by_sheet.then_some(sheet.as_str()), prefix),
                    sheet: Some(sheet.clone()),
                    content: Content::Sheet(sheet),
                })
                .collect())
        }
        Format::SqlDump => {
            let (tables, encoding) = read_dump(path)?;
            let named_by_table = tables.len() > 1;
            Ok(tables
                .into_iter()
                .map(|table| {
                    let sheet = named_by_table.then(|| table.name.clone());
                    Source {
                        path: path.to_path_buf(),
                        table: table_name(path, sheet.as_deref(), prefix),
                        sheet,
                        content: Content::Dump { table, encoding },
                    }
                })
                .collect())
        }
    }
}

fn read_dump(path: &Path) -> Result<(Vec<sql_dump::Table>, Encoding)> {
    let bytes = std::fs::read(path).map_err(Error::io(format!("reading {}", path.display())))?;
    let unreadable = |error: sql_dump::DumpError| {
        let separator = if matches!(error, sql_dump::DumpError::Syntax { .. }) { "," } else { "" };
        Error::UnsupportedFile(format!("{}{separator} {error}", path.display()))
    };
    let (text, encoding) = sql_dump::decode(&bytes).map_err(unreadable)?;
    Ok((sql_dump::parse(&text).map_err(unreadable)?, encoding))
}

/// DuckDB can read a sheet but not list them, so calamine reads the workbook's sheets.
/// Empty ones, such as an unused default `Tabelle1`, are left out.
fn sheets_with_cells(path: &Path) -> Result<Vec<String>> {
    let unreadable = |error: calamine::XlsxError| {
        Error::UnsupportedFile(format!(
            "{} can't be read as an Excel workbook: {error}",
            path.display()
        ))
    };
    let mut workbook: Xlsx<_> = open_workbook(path).map_err(unreadable)?;
    let mut sheets = Vec::new();
    for sheet in workbook.sheet_names() {
        if !workbook
            .worksheet_range(&sheet)
            .map_err(unreadable)?
            .is_empty()
        {
            sheets.push(sheet);
        }
    }
    Ok(sheets)
}

struct Imported {
    rows: u64,
    encoding: Option<Encoding>,
    text_columns: Vec<String>,
}

fn import_source(connection: &Connection, source: &Source, relations: &[Relation]) -> Result<Imported> {
    match &source.content {
        Content::Sheet(sheet) => import_sheet(connection, source, sheet, relations),
        Content::Csv => {
            let (rows, encoding) = import_csv(connection, source, relations)?;
            Ok(Imported { rows, encoding: Some(encoding), text_columns: Vec::new() })
        }
        Content::Dump { table, encoding } => Ok(Imported {
            rows: import_dump(connection, &source.table, table, relations)?,
            encoding: Some(*encoding),
            text_columns: Vec::new(),
        }),
    }
}

fn import_csv(connection: &Connection, source: &Source, relations: &[Relation]) -> Result<(u64, Encoding)> {
    let read = |encoding: Encoding| {
        format!(
            "read_csv({}, encoding = '{}')",
            quote_literal(&source.path.to_string_lossy()),
            encoding.duckdb_name()
        )
    };
    match create_table(connection, relations, &source.table, &read(Encoding::Utf8)) {
        Ok(rows) => Ok((rows, Encoding::Utf8)),
        Err(error) if is_invalid_utf8(&error) => Ok((
            create_table(connection, relations, &source.table, &read(Encoding::Latin1))?,
            Encoding::Latin1,
        )),
        Err(error) => Err(error),
    }
}

/// Checks for rows before creating the table, so a sheet that can't be read doesn't
/// replace a table from an earlier import. DuckDB guesses a column's type from its first
/// rows; when a later cell doesn't fit, such as `-` in a number column, the sheet is read
/// again with that column as text.
fn import_sheet(connection: &Connection, source: &Source, sheet: &str, relations: &[Relation]) -> Result<Imported> {
    // Downloaded from duckdb.org on first use, then cached in ~/.duckdb/extensions.
    connection.execute_batch("INSTALL excel; LOAD excel;")?;
    let read = |options: &str| {
        format!(
            "read_xlsx({}, sheet = {}{options})",
            quote_literal(&source.path.to_string_lossy()),
            quote_literal(sheet)
        )
    };
    // Counted on the text read: the typed read already fails here on a cell like `-`.
    let rows: i64 = connection
        .query_row(
            &format!("SELECT count(*) FROM {}", read(", all_varchar = true")),
            [],
            |row| row.get(0),
        )
        .map_err(|error| {
            if error.to_string().contains("No rows found") {
                Error::EmptySheet(sheet.to_owned())
            } else {
                Error::DuckDb(error)
            }
        })?;
    if rows == 0 {
        return Err(Error::EmptySheet(sheet.to_owned()));
    }
    match create_table(connection, relations, &source.table, &read("")) {
        Ok(rows) => Ok(Imported {
            rows,
            encoding: None,
            text_columns: Vec::new(),
        }),
        Err(error) if error.to_string().contains("Failed to parse cell") => {
            let typed = read(", ignore_errors = true");
            let text = read(", all_varchar = true");
            create_table_keeping_text(connection, relations, &source.table, &typed, &text)
        }
        Err(error) => Err(error),
    }
}

/// Appends the values as text (bytes for `BLOB` columns) to a staging table, then creates
/// the table with the dump's types from it, in one transaction: a value that doesn't fit
/// its type fails the import and leaves an existing table of the same name alone.
fn import_dump(connection: &Connection, table: &str, dump: &sql_dump::Table, relations: &[Relation]) -> Result<u64> {
    let staging: String = connection.query_row("SELECT 'matchduck_staging_' || uuid()", [], |row| row.get(0))?;
    let is_blob = |column: &sql_dump::Column| column.data_type == "BLOB";
    let staging_columns = dump
        .columns
        .iter()
        .map(|column| {
            let data_type = if is_blob(column) { "BLOB" } else { "VARCHAR" };
            format!("{} {data_type}", quote_identifier(&column.name))
        })
        .collect::<Vec<_>>()
        .join(", ");
    let casts: Vec<String> = dump
        .columns
        .iter()
        .map(|column| {
            let name = quote_identifier(&column.name);
            match column.data_type.as_str() {
                "BLOB" | "VARCHAR" => name,
                // A date may be written with a time, as `'2013-08-12T00:00:00'`.
                "DATE" => format!("CAST(CAST({name} AS TIMESTAMP) AS DATE)"),
                data_type => format!("CAST({name} AS {data_type})"),
            }
        })
        .collect();
    replace_table(connection, table, relations, || {
        connection.execute_batch(&format!(
            "CREATE TABLE {} ({staging_columns})",
            quote_identifier(&staging)
        ))?;
        let mut appender = connection.appender(&staging)?;
        for row in &dump.rows {
            let values = row.iter().zip(&dump.columns).map(|(value, column)| {
                staging_value(value, is_blob(column), &column.data_type)
            });
            appender.append_row(duckdb::appender_params_from_iter(values))?;
        }
        appender.flush()?;
        drop(appender);
        check_casts(connection, &staging, dump, &casts)?;
        let select = casts
            .iter()
            .zip(&dump.columns)
            .map(|(cast, column)| format!("{cast} AS {}", quote_identifier(&column.name)))
            .collect::<Vec<_>>()
            .join(", ");
        connection.execute_batch(&format!(
            "CREATE OR REPLACE TABLE {} AS SELECT {select} FROM {staging}; DROP TABLE {staging}",
            quote_identifier(table),
            staging = quote_identifier(&staging)
        ))?;
        Ok(())
    })?;
    Ok(dump.rows.len() as u64)
}

fn staging_value(value: &Literal, blob: bool, data_type: &str) -> duckdb::types::Value {
    use duckdb::types::Value;
    match value {
        Literal::Null => Value::Null,
        Literal::Binary(bytes) => Value::Blob(bytes.clone()),
        Literal::Text(text) if blob => Value::Blob(text.as_bytes().to_vec()),
        // Stored as written, without a time-zone shift.
        Literal::Text(text) if matches!(data_type, "TIMESTAMP" | "DATE") => {
            Value::Text(text.trim_end_matches(['Z', 'z']).to_owned())
        }
        Literal::Text(text) | Literal::Number(text) => Value::Text(text.clone()),
    }
}

/// Names the first column whose values don't fit its type, with one such value, before
/// DuckDB's own cast error would say only the value.
fn check_casts(
    connection: &Connection,
    staging: &str,
    dump: &sql_dump::Table,
    casts: &[String],
) -> Result<()> {
    for (column, cast) in dump.columns.iter().zip(casts) {
        if matches!(column.data_type.as_str(), "BLOB" | "VARCHAR") {
            continue;
        }
        let name = quote_identifier(&column.name);
        let sql = format!(
            "SELECT {name} FROM {} WHERE {name} IS NOT NULL AND {} IS NULL LIMIT 1",
            quote_identifier(staging),
            cast.replace("CAST(", "TRY_CAST(")
        );
        let mut statement = connection.prepare(&sql)?;
        let mut rows = statement.query([])?;
        if let Some(row) = rows.next()? {
            let value: String = row.get(0)?;
            return Err(Error::UnsupportedFile(format!(
                "the value '{value}' in column {} of {} isn't a valid {}; correct it in the dump",
                column.name, dump.name, column.data_type
            )));
        }
    }
    Ok(())
}

/// Joins a typed read that turned unreadable cells into NULL with a read of every cell as
/// text, row by row. A column takes the text read where the typed read lost a value, else
/// the typed read: no value is lost, and clean columns keep their type. (A text read alone
/// turns dates into Excel's day numbers, such as 46359.)
fn create_table_keeping_text(
    connection: &Connection,
    relations: &[Relation],
    table: &str,
    typed: &str,
    text: &str,
) -> Result<Imported> {
    let mut statement = connection.prepare(&format!("DESCRIBE SELECT * FROM {text}"))?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<duckdb::Result<Vec<_>>>()?;
    let lost_counts = columns
        .iter()
        .map(|column| {
            format!(
                "count(*) FILTER (WHERE typed.{column} IS NULL AND text.{column} IS NOT NULL \
                 AND trim(text.{column}) <> '')",
                column = quote_identifier(column)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let joined = format!("{typed} AS typed POSITIONAL JOIN {text} AS text");
    let lost: Vec<i64> =
        connection.query_row(&format!("SELECT {lost_counts} FROM {joined}"), [], |row| {
            (0..columns.len()).map(|index| row.get(index)).collect()
        })?;
    let text_columns: Vec<String> = columns
        .iter()
        .zip(&lost)
        .filter(|(_, lost)| **lost > 0)
        .map(|(column, _)| column.clone())
        .collect();
    let select = columns
        .iter()
        .map(|column| {
            let side = if text_columns.contains(column) {
                "text"
            } else {
                "typed"
            };
            format!("{side}.{0} AS {0}", quote_identifier(column))
        })
        .collect::<Vec<_>>()
        .join(", ");
    let rows = create_table(
        connection,
        relations,
        table,
        &format!("(SELECT {select} FROM {joined})"),
    )?;
    Ok(Imported {
        rows,
        encoding: None,
        text_columns,
    })
}

/// Returns the number of imported rows, which DuckDB reports as the statement's result.
fn create_table(connection: &Connection, relations: &[Relation], table: &str, read: &str) -> Result<u64> {
    let sql = format!(
        "CREATE OR REPLACE TABLE {} AS SELECT * FROM {read}",
        quote_identifier(table)
    );
    replace_table(connection, table, relations, || {
        let rows: i64 = connection.query_row(&sql, [], |row| row.get(0))?;
        narrow_integer_columns(connection, table)?;
        Ok(rows.max(0) as u64)
    })
}

/// Each attempt has its own transaction so encoding and cell-type retries start clean.
pub(crate) fn replace_table<T>(
    connection: &Connection,
    table: &str,
    relations: &[Relation],
    replace: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let affected = relations.iter().any(|relation| {
        relation.table.eq_ignore_ascii_case(table) || relation.ref_table.eq_ignore_ascii_case(table)
    });
    in_transaction(connection, || {
        if affected {
            relations::apply_keys_in_transaction(connection, &[])?;
        }
        let result = replace()?;
        if affected {
            relations::apply_keys_in_transaction(connection, relations)?;
        }
        Ok(result)
    })
}

/// DuckDB has no error code for this; its message says "Invalid unicode … not utf-8 encoded".
fn is_invalid_utf8(error: &Error) -> bool {
    matches!(error, Error::DuckDb(source) if source.to_string().contains("Invalid unicode"))
}

/// DuckDB reads whole numbers in CSV files as BIGINT, and every number in a workbook as
/// DOUBLE. Beekeeper's DuckDB driver returns BIGINT values of a row it followed as text and
/// can't follow the next key from there, while INTEGER works; so columns whose values are
/// all whole numbers that fit become INTEGER.
fn narrow_integer_columns(connection: &Connection, table: &str) -> Result<()> {
    let mut statement = connection.prepare(
        "SELECT column_name FROM duckdb_columns() \
         WHERE database_name = current_database() AND schema_name = 'main' \
           AND table_name = ? AND data_type IN ('BIGINT', 'DOUBLE') ORDER BY column_index",
    )?;
    let columns = statement
        .query_map([table], |row| row.get::<_, String>(0))?
        .collect::<duckdb::Result<Vec<_>>>()?;
    for column in columns {
        let fits: bool = connection.query_row(
            &format!(
                "SELECT coalesce(bool_and({column} = trunc({column})) \
                 AND min({column}) >= -2147483648 AND max({column}) <= 2147483647, true) FROM {table}",
                column = quote_identifier(&column),
                table = quote_identifier(table),
            ),
            [],
            |row| row.get(0),
        )?;
        if fits {
            connection.execute_batch(&format!(
                "ALTER TABLE {} ALTER COLUMN {} TYPE INTEGER",
                quote_identifier(table),
                quote_identifier(&column)
            ))?;
        }
    }
    Ok(())
}

/// `prefix_file` (or `prefix_file_sheet`) without the extension, reduced to letters,
/// digits, and underscores so the table can be written in SQL without quotes: prefix
/// `sharc` and `dbo_Ort_2026-12-07.csv` give `sharc_dbo_Ort_2026_12_07`. An empty prefix
/// leaves the file name alone.
pub fn table_name(path: &Path, sheet: Option<&str>, prefix: &str) -> String {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = sanitize_name(&format!("{prefix}_{stem}_{}", sheet.unwrap_or_default()));
    match name.chars().next() {
        None => "imported".to_owned(),
        Some(first) if first.is_ascii_digit() => format!("t_{name}"),
        Some(_) => name,
    }
}

pub(crate) fn sanitize_name(raw: &str) -> String {
    let mut name = String::new();
    for character in raw.chars() {
        if character.is_alphanumeric() {
            name.push(character);
        } else if !name.is_empty() && !name.ends_with('_') {
            name.push('_');
        }
    }
    name.trim_end_matches('_').to_owned()
}

fn quote_literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn outcomes_serialize_with_camel_case_fields() {
        let outcome = ImportOutcome::Imported {
            path: PathBuf::from("/data/Kino.csv"),
            sheet: None,
            table: "Kino".into(),
            rows: 1,
            encoding: Some(Encoding::Utf8),
            text_columns: vec!["FFANr".into()],
        };

        let json = serde_json::to_value(outcome).unwrap();

        assert_eq!(json["status"], "imported");
        assert_eq!(json["textColumns"], serde_json::json!(["FFANr"]));
    }

    #[test]
    fn table_names_need_no_quotes() {
        assert_eq!(
            table_name(Path::new("/data/Theater.csv"), None, ""),
            "Theater"
        );
        assert_eq!(
            table_name(Path::new("/data/Theater.csv"), None, "sharc"),
            "sharc_Theater"
        );
        assert_eq!(
            table_name(
                Path::new("dbo_Ort_2026-12-07_123050.sql.csv"),
                None,
                "VS DATA"
            ),
            "VS_DATA_dbo_Ort_2026_12_07_123050_sql"
        );
        assert_eq!(
            table_name(Path::new("Orte (alt) .csv"), None, ""),
            "Orte_alt"
        );
        assert_eq!(
            table_name(Path::new("2026 Umsatz.csv"), None, ""),
            "t_2026_Umsatz"
        );
        assert_eq!(
            table_name(Path::new("Übersicht.csv"), None, "1"),
            "t_1_Übersicht"
        );
        assert_eq!(table_name(Path::new("---.csv"), None, ""), "imported");
        assert_eq!(
            table_name(Path::new("FFA SHARC.xlsx"), Some("Kinos 2026"), "sharc"),
            "sharc_FFA_SHARC_Kinos_2026"
        );
    }

    #[test]
    fn suggests_the_common_folder_and_flags_replacements_and_collisions() {
        let paths = [
            PathBuf::from("/exports/sharc db/Adresse.csv"),
            PathBuf::from("/exports/sharc db/adresse.CSV"),
            PathBuf::from("/exports/sharc db/Ort.csv"),
        ];
        assert_eq!(suggest_prefix(&paths).as_deref(), Some("sharc_db"));
        assert_eq!(
            suggest_prefix(&[PathBuf::from("/a/Ort.csv"), PathBuf::from("/b/Ort.csv")]),
            None
        );

        let planned = plan(&paths, "sharc", &["SHARC_ORT".to_owned()]);

        let summary: Vec<(String, bool, bool)> = planned
            .files
            .into_iter()
            .map(|file| (file.table, file.replaces, file.collides))
            .collect();
        assert_eq!(
            summary,
            [
                ("sharc_Adresse".to_owned(), false, true),
                ("sharc_adresse".to_owned(), false, true),
                ("sharc_Ort".to_owned(), true, false),
            ]
        );
    }

    fn scratch_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("matchduck-test-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("create scratch folder");
        dir
    }

    fn texts(connection: &Connection, sql: &str) -> Vec<String> {
        let mut statement = connection.prepare(sql).expect("prepare");
        statement
            .query_map([], |row| row.get::<_, String>(0))
            .expect("query")
            .collect::<duckdb::Result<_>>()
            .expect("rows")
    }

    #[test]
    fn imports_utf8_and_falls_back_to_latin1() {
        let dir = scratch_dir("encoding");
        fs::write(dir.join("utf8.csv"), "OrtID;Ort\n1;R\u{fc}sselsheim\n").unwrap();
        fs::write(
            dir.join("latin1.csv"),
            b"OrtID;Ort\n1;R\xfcsselsheim\n2;T\xf6nning\n",
        )
        .unwrap();
        let connection = Connection::open_in_memory().unwrap();

        let outcomes = import_files(
            &connection,
            &[dir.join("utf8.csv"), dir.join("latin1.csv")],
            "",
        );

        let summary: Vec<String> = outcomes
            .iter()
            .map(|outcome| match outcome {
                ImportOutcome::Imported {
                    table,
                    rows,
                    encoding: Some(encoding),
                    ..
                } => {
                    format!("{table} {rows} {}", encoding.duckdb_name())
                }
                ImportOutcome::Imported { .. } => panic!("a CSV file without encoding"),
                ImportOutcome::Failed { error, .. } => panic!("import failed: {error}"),
            })
            .collect();
        assert_eq!(summary, ["utf8 1 utf-8", "latin1 2 latin-1"]);
        assert_eq!(
            texts(&connection, "SELECT Ort FROM latin1 ORDER BY OrtID"),
            ["Rüsselsheim", "Tönning"]
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn whole_numbers_that_fit_become_integer() {
        let dir = scratch_dir("integer");
        let file = dir.join("Theater.csv");
        fs::write(
            &file,
            "TheaterID,Besucher,Leer,Preis\n10,3000000000,,7.5\n-2147483648,1,,8\n",
        )
        .unwrap();
        let connection = Connection::open_in_memory().unwrap();

        import_files(&connection, &[file], "");

        assert_eq!(
            texts(
                &connection,
                "SELECT column_name || ' ' || data_type FROM duckdb_columns() WHERE table_name = 'Theater' ORDER BY column_index"
            ),
            [
                "TheaterID INTEGER",
                "Besucher BIGINT",
                "Leer VARCHAR",
                "Preis DOUBLE"
            ]
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn reimport_replaces_the_table_and_failures_stay_per_file() {
        let dir = scratch_dir("replace");
        let file = dir.join("Theater.csv");
        let connection = Connection::open_in_memory().unwrap();
        fs::write(&file, "TheaterID,Theater\n1,Union 1\n").unwrap();
        import_files(&connection, std::slice::from_ref(&file), "");
        fs::write(&file, "TheaterID,Theater\n1,Union 1\n2,Kino\n").unwrap();

        let outcomes = import_files(&connection, &[dir.join("missing.csv"), file], "");

        assert!(matches!(&outcomes[0], ImportOutcome::Failed { .. }));
        assert!(matches!(
            &outcomes[1],
            ImportOutcome::Imported { rows: 2, .. }
        ));
        assert_eq!(
            texts(
                &connection,
                "SELECT Theater FROM Theater ORDER BY TheaterID"
            ),
            ["Union 1", "Kino"]
        );
        fs::remove_dir_all(dir).ok();
    }

    const THEATER_DUMP: &str = "CREATE TABLE [dbo].Theater (\n\
          TheaterID int IDENTITY(1,1) NOT NULL,\n\
          Theater varchar(50)  NOT NULL,\n\
          Liefersperre bit  NOT NULL,\n\
          FFANr int  NOT NULL,\n\
          Betreiberwechseldatum datetime  NULL,\n\
          Eroeffnung date  NULL,\n\
          Garantie numeric  NOT NULL,\n\
          TheaterChangeUID timestamp  NOT NULL,\n\
        )\n\
        \n\
        ALTER TABLE [dbo].Theater ADD CONSTRAINT PK__Theater__TheaterID PRIMARY KEY (TheaterID);\
        insert into [dbo].[Theater] ([TheaterID], [Theater], [Liefersperre], [FFANr], [Betreiberwechseldatum], [Eroeffnung], [Garantie], [TheaterChangeUID]) \
        values (44, 'Mike''s Kino', 0, 0, '2013-08-12T23:30:00.000Z', '2001-05-01', 0, X'00000000004fdce5');\n\
        insert into [dbo].[Theater] ([TheaterID], [Theater], [Liefersperre], [FFANr], [Betreiberwechseldatum], [Eroeffnung], [Garantie], [TheaterChangeUID]) \
        values (45, 'Union\r\nFilmtheater', 1, 4711, NULL, '2001-05-01T00:00:00.000Z', 12, X'00000000004fdce6');\n";

    #[test]
    fn imports_a_sql_dump_with_its_types() {
        let dir = scratch_dir("dump");
        let file = dir.join("dbo_Theater_2026-12-07_123050.sql");
        fs::write(&file, THEATER_DUMP).unwrap();
        let connection = Connection::open_in_memory().unwrap();

        let outcomes = import_files(&connection, &[file], "tobis");

        match &outcomes[..] {
            [
                ImportOutcome::Imported {
                    table,
                    sheet: None,
                    rows: 2,
                    encoding: Some(Encoding::Utf8),
                    ..
                },
            ] => assert_eq!(table, "tobis_dbo_Theater_2026_12_07_123050"),
            other => panic!("unexpected outcome: {}", serde_json::to_string(other).unwrap()),
        }
        assert_eq!(
            texts(
                &connection,
                "SELECT column_name || ' ' || data_type FROM duckdb_columns() \
                 WHERE table_name = 'tobis_dbo_Theater_2026_12_07_123050' ORDER BY column_index"
            ),
            [
                "TheaterID INTEGER",
                "Theater VARCHAR",
                "Liefersperre BOOLEAN",
                "FFANr INTEGER",
                "Betreiberwechseldatum TIMESTAMP",
                "Eroeffnung DATE",
                "Garantie DECIMAL(18,0)",
                "TheaterChangeUID BLOB"
            ]
        );
        assert_eq!(
            texts(
                &connection,
                "SELECT concat_ws(' | ', Theater, Liefersperre, FFANr, Betreiberwechseldatum, Eroeffnung, \
                 Garantie, hex(TheaterChangeUID)) FROM tobis_dbo_Theater_2026_12_07_123050 ORDER BY TheaterID"
            ),
            [
                "Mike's Kino | false | 0 | 2013-08-12 23:30:00 | 2001-05-01 | 0 | 00000000004FDCE5",
                "Union\r\nFilmtheater | true | 4711 | 2001-05-01 | 12 | 00000000004FDCE6"
            ]
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_dump_with_several_tables_gives_one_table_each() {
        let dir = scratch_dir("dump-tables");
        let file = dir.join("vs.sql");
        fs::write(
            &file,
            "CREATE TABLE [dbo].[Ort] (OrtID int, Ort varchar(50));\n\
             CREATE TABLE [dbo].[Adresse] (AdresseID int, OrtID int);\n\
             INSERT INTO [dbo].[Ort] VALUES (1, 'Köln'), (2, 'Bonn');",
        )
        .unwrap();

        let planned = plan(std::slice::from_ref(&file), "tobis", &[]);

        let summary: Vec<(Option<String>, String)> = planned
            .files
            .into_iter()
            .map(|file| (file.sheet, file.table))
            .collect();
        assert_eq!(
            summary,
            [
                (Some("Ort".into()), "tobis_vs_Ort".into()),
                (Some("Adresse".into()), "tobis_vs_Adresse".into())
            ]
        );
        let connection = Connection::open_in_memory().unwrap();
        let outcomes = import_files(&connection, &[file], "tobis");
        assert!(matches!(&outcomes[1], ImportOutcome::Imported { rows: 0, .. }));
        assert_eq!(
            texts(&connection, "SELECT Ort FROM tobis_vs_Ort ORDER BY OrtID"),
            ["Köln", "Bonn"]
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_broken_dump_fails_and_leaves_the_earlier_table() {
        let dir = scratch_dir("dump-broken");
        let file = dir.join("Ort.sql");
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch("CREATE TABLE Ort_matchduck_staging AS SELECT 'keep' AS marker").unwrap();
        fs::write(&file, "CREATE TABLE Ort (OrtID int, Ort varchar(50))\nINSERT INTO Ort VALUES (1, 'Köln')").unwrap();
        import_files(&connection, std::slice::from_ref(&file), "");
        fs::write(&file, "CREATE TABLE Ort (OrtID int, Ort varchar(50))\nINSERT INTO Ort VALUES (1, 'Köln'), (2, 'Bonn')").unwrap();
        import_files(&connection, std::slice::from_ref(&file), "");
        assert_eq!(texts(&connection, "SELECT marker FROM Ort_matchduck_staging"), ["keep"]);
        let broken = [
            "CREATE TABLE Ort (OrtID int, Ort varchar(50))\nINSERT INTO Ort VALUES (3, upper('Bonn'))",
            "CREATE TABLE Ort (OrtID int, Ort varchar(50))\nINSERT INTO Ort VALUES ('drei', 'Bonn')",
        ];

        let errors: Vec<String> = broken
            .iter()
            .map(|dump| {
                fs::write(&file, dump).unwrap();
                match &import_files(&connection, std::slice::from_ref(&file), "")[..] {
                    [ImportOutcome::Failed { error, .. }] => error.replace(&dir.display().to_string(), "DIR"),
                    other => panic!("unexpected outcome: {}", serde_json::to_string(other).unwrap()),
                }
            })
            .collect();

        assert_eq!(
            errors,
            [
                "DIR/Ort.sql, line 2: the value upper isn't a literal; matchduck reads only text, numbers, hex values, and NULL",
                "the value 'drei' in column OrtID of Ort isn't a valid INTEGER; correct it in the dump"
            ]
        );
        assert_eq!(texts(&connection, "SELECT Ort FROM Ort ORDER BY OrtID"), ["Köln", "Bonn"]);
        assert_eq!(
            texts(&connection, "SELECT table_name FROM duckdb_tables() ORDER BY table_name"),
            ["Ort", "Ort_matchduck_staging"]
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_windows_1252_dump_imports_as_latin1() {
        let dir = scratch_dir("dump-latin1");
        let file = dir.join("Ort.sql");
        fs::write(
            &file,
            b"CREATE TABLE Ort (OrtID int, Ort varchar(50))\nINSERT INTO Ort VALUES (1, 'T\xf6nning \x84Mitte\x93')",
        )
        .unwrap();
        let connection = Connection::open_in_memory().unwrap();

        let outcomes = import_files(&connection, &[file], "");

        assert!(matches!(
            &outcomes[..],
            [ImportOutcome::Imported { encoding: Some(Encoding::Latin1), .. }]
        ));
        assert_eq!(texts(&connection, "SELECT Ort FROM Ort"), ["Tönning „Mitte“"]);
        fs::remove_dir_all(dir).ok();
    }

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    #[test]
    fn workbooks_give_a_table_per_sheet_and_old_excel_files_are_refused() {
        let planned = plan(
            &[
                fixture("two sheets.xlsx"),
                fixture("Ort.xlsx"),
                PathBuf::from("/exports/FFA.xls"),
            ],
            "sharc",
            &[],
        );

        let summary: Vec<(Option<String>, String, bool)> = planned
            .files
            .into_iter()
            .map(|file| (file.sheet, file.table, file.error.is_some()))
            .collect();
        assert_eq!(
            summary,
            [
                (Some("Kinos".into()), "sharc_two_sheets_Kinos".into(), false),
                (
                    Some("Notizen 2026".into()),
                    "sharc_two_sheets_Notizen_2026".into(),
                    false
                ),
                (Some("Tabelle1".into()), "sharc_Ort".into(), false),
                (None, String::new(), true),
            ]
        );
    }

    /// Needs DuckDB's excel extension, which the first run downloads from duckdb.org.
    #[test]
    fn imports_sheets_with_whole_numbers_as_integer_and_refuses_sheets_without_rows() {
        let connection = Connection::open_in_memory().unwrap();

        let outcomes = import_files(&connection, &[fixture("two sheets.xlsx")], "");

        assert!(matches!(
            &outcomes[0],
            ImportOutcome::Imported {
                rows: 2,
                encoding: None,
                ..
            }
        ));
        assert!(matches!(
            &outcomes[1],
            ImportOutcome::Failed { error, .. } if error.contains("Notizen 2026")
        ));
        assert_eq!(
            texts(
                &connection,
                "SELECT column_name || ' ' || data_type FROM duckdb_columns() \
                 WHERE table_name = 'two_sheets_Kinos' ORDER BY column_index"
            ),
            ["TheaterID INTEGER", "Theater VARCHAR", "Umsatz DOUBLE"]
        );
        assert_eq!(
            texts(
                &connection,
                "SELECT Theater FROM two_sheets_Kinos ORDER BY TheaterID"
            ),
            ["Union 1", "Kino Ä"]
        );
    }

    /// Needs DuckDB's excel extension, which the first run downloads from duckdb.org.
    #[test]
    fn keeps_columns_with_non_numbers_as_text_and_skips_empty_sheets() {
        let path = fixture("mixed.xlsx");
        let planned = plan(std::slice::from_ref(&path), "", &[]);
        let tables: Vec<&str> = planned
            .files
            .iter()
            .map(|file| file.table.as_str())
            .collect();
        assert_eq!(tables, ["mixed"]);
        let connection = Connection::open_in_memory().unwrap();

        let outcomes = import_files(&connection, &[path], "");

        match &outcomes[..] {
            [
                ImportOutcome::Imported {
                    text_columns,
                    rows: 3,
                    ..
                },
            ] => {
                assert_eq!(text_columns, &["FFANr"])
            }
            other => panic!(
                "unexpected outcome: {}",
                serde_json::to_string(other).unwrap()
            ),
        }
        assert_eq!(
            texts(
                &connection,
                "SELECT column_name || ' ' || data_type FROM duckdb_columns() \
                 WHERE table_name = 'mixed' ORDER BY column_index"
            ),
            [
                "KinoID INTEGER",
                "Name VARCHAR",
                "FFANr VARCHAR",
                "Datum DATE"
            ]
        );
        assert_eq!(
            texts(
                &connection,
                "SELECT FFANr || ' ' || Datum FROM mixed ORDER BY KinoID"
            ),
            ["123 2026-12-03", "456 2026-12-04", "- 2026-12-05"]
        );
    }
}

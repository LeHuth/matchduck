//! Imports CSV files and Excel workbooks as tables: one table per CSV file and per sheet,
//! named after the source prefix, the file, and (in a workbook with several sheets) the
//! sheet, replacing a table of the same name. DuckDB detects the delimiter, header, and
//! column types.

use std::path::{Path, PathBuf};

use calamine::{Reader, Xlsx, open_workbook};
use duckdb::Connection;
use serde::Serialize;

use crate::catalog::quote_identifier;
use crate::error::{Error, Result};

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
        sheet: Option<String>,
        table: String,
        rows: u64,
        /// The text encoding a CSV file was read with; None for workbooks.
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
}

impl Encoding {
    fn duckdb_name(self) -> &'static str {
        match self {
            Encoding::Utf8 => "utf-8",
            Encoding::Latin1 => "latin-1",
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
    pub sheet: Option<String>,
    /// Empty when the file can't be imported; `error` then says why.
    pub table: String,
    pub error: Option<String>,
    /// A table of this name exists and would be replaced.
    pub replaces: bool,
    /// Another file or sheet of the same import gets the same table name; the later one wins.
    pub collides: bool,
}

/// One table to create: a CSV file, or one sheet of a workbook.
struct Source {
    path: PathBuf,
    sheet: Option<String>,
    table: String,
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
pub fn import_files(
    connection: &Connection,
    paths: &[PathBuf],
    prefix: &str,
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
            outcomes.push(match import_source(connection, &source) {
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

#[derive(PartialEq)]
enum Format {
    Csv,
    Workbook,
}

/// By extension: `.xlsx` is a workbook, everything else is read as CSV.
fn format(path: &Path) -> Result<Format> {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase());
    match extension.as_deref() {
        Some("xlsx") => Ok(Format::Workbook),
        Some("xls") => Err(Error::UnsupportedFile(format!(
            "{} is in the old Excel format (.xls); save it as .xlsx and import that",
            path.display()
        ))),
        _ => Ok(Format::Csv),
    }
}

/// A CSV file is one source; a workbook is one source per sheet that isn't empty. A
/// workbook with a single such sheet is named like a CSV file, without the sheet.
fn sources(path: &Path, prefix: &str) -> Result<Vec<Source>> {
    if format(path)? == Format::Csv {
        return Ok(vec![Source {
            path: path.to_path_buf(),
            sheet: None,
            table: table_name(path, None, prefix),
        }]);
    }
    let sheets = sheets_with_cells(path)?;
    let named_by_sheet = sheets.len() > 1;
    Ok(sheets
        .into_iter()
        .map(|sheet| Source {
            path: path.to_path_buf(),
            table: table_name(path, named_by_sheet.then_some(sheet.as_str()), prefix),
            sheet: Some(sheet),
        })
        .collect())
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

fn import_source(connection: &Connection, source: &Source) -> Result<Imported> {
    let imported = match &source.sheet {
        Some(sheet) => import_sheet(connection, source, sheet)?,
        None => {
            let (rows, encoding) = import_csv(connection, source)?;
            Imported {
                rows,
                encoding: Some(encoding),
                text_columns: Vec::new(),
            }
        }
    };
    narrow_integer_columns(connection, &source.table)?;
    Ok(imported)
}

fn import_csv(connection: &Connection, source: &Source) -> Result<(u64, Encoding)> {
    let read = |encoding: Encoding| {
        format!(
            "read_csv({}, encoding = '{}')",
            quote_literal(&source.path.to_string_lossy()),
            encoding.duckdb_name()
        )
    };
    match create_table(connection, &source.table, &read(Encoding::Utf8)) {
        Ok(rows) => Ok((rows, Encoding::Utf8)),
        Err(error) if is_invalid_utf8(&error) => Ok((
            create_table(connection, &source.table, &read(Encoding::Latin1))?,
            Encoding::Latin1,
        )),
        Err(error) => Err(error),
    }
}

/// Checks for rows before creating the table, so a sheet that can't be read doesn't
/// replace a table from an earlier import. DuckDB guesses a column's type from its first
/// rows; when a later cell doesn't fit, such as `-` in a number column, the sheet is read
/// again with that column as text.
fn import_sheet(connection: &Connection, source: &Source, sheet: &str) -> Result<Imported> {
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
    match create_table(connection, &source.table, &read("")) {
        Ok(rows) => Ok(Imported {
            rows,
            encoding: None,
            text_columns: Vec::new(),
        }),
        Err(error) if error.to_string().contains("Failed to parse cell") => {
            let typed = read(", ignore_errors = true");
            let text = read(", all_varchar = true");
            create_table_keeping_text(connection, &source.table, &typed, &text)
        }
        Err(error) => Err(error),
    }
}

/// Joins a typed read that turned unreadable cells into NULL with a read of every cell as
/// text, row by row. A column takes the text read where the typed read lost a value, else
/// the typed read: no value is lost, and clean columns keep their type. (A text read alone
/// turns dates into Excel's day numbers, such as 46359.)
fn create_table_keeping_text(
    connection: &Connection,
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
fn create_table(connection: &Connection, table: &str, read: &str) -> Result<u64> {
    let sql = format!(
        "CREATE OR REPLACE TABLE {} AS SELECT * FROM {read}",
        quote_identifier(table)
    );
    let rows: i64 = connection.query_row(&sql, [], |row| row.get(0))?;
    Ok(rows.max(0) as u64)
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

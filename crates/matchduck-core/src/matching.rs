//! Writes the SQL that matches two tables on one column each, such as
//! `VSTobis_Theater.FFANr` and `sharc_saal."Kino FFA ID"`. Rows that share a key in one
//! table (one row per screen) collapse into the first of them, with their count, so the
//! result has one row per key. The user can change the SQL before running or saving it.

use serde::Deserialize;

use crate::catalog::{Catalog, Table, quote_identifier};
use crate::error::{Error, Result};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JoinKind {
    /// Every row of both tables, matched where possible (FULL JOIN).
    All,
    /// Every row of the first table (LEFT JOIN).
    Left,
    /// Only rows found in both tables (JOIN).
    Matches,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchSpec {
    pub left: String,
    pub left_column: String,
    pub right: String,
    pub right_column: String,
    pub join: JoinKind,
    /// Treats `0` as no value, as exports often use it for "no number".
    pub ignore_zero: bool,
}

/// One table of the match, with the names its columns get in the result.
struct Side<'a> {
    alias: &'static str,
    table: &'a Table,
    key_column: String,
    /// Names the side in `found_in`, in the row count column, and before colliding columns.
    label: String,
}

pub fn match_sql(catalog: &Catalog, spec: &MatchSpec) -> Result<String> {
    let (left_table, left_column) = resolve(catalog, &spec.left, &spec.left_column)?;
    let (right_table, right_column) = resolve(catalog, &spec.right, &spec.right_column)?;
    let (left_label, right_label) = labels(&left_table.name, &right_table.name);
    let left = Side {
        alias: "a",
        table: left_table,
        key_column: left_column,
        label: left_label,
    };
    let right = Side {
        alias: "b",
        table: right_table,
        key_column: right_column,
        label: right_label,
    };
    let join = match spec.join {
        JoinKind::All => "FULL JOIN",
        JoinKind::Left => "LEFT JOIN",
        JoinKind::Matches => "JOIN",
    };
    let mut columns = vec![
        "coalesce(a.matchduck_key, b.matchduck_key) AS match_key".to_owned(),
        format!(
            "CASE WHEN a.matchduck_rows IS NOT NULL AND b.matchduck_rows IS NOT NULL THEN 'both'\n         \
             WHEN a.matchduck_rows IS NOT NULL THEN {} ELSE {} END AS found_in",
            quote_literal(&left.label),
            quote_literal(&right.label)
        ),
    ];
    columns.extend(result_columns(&left, &right));
    columns.extend(result_columns(&right, &left));
    Ok(format!(
        "WITH {},\n{}\nSELECT\n    {}\nFROM a {join} b ON a.matchduck_key = b.matchduck_key\nORDER BY match_key NULLS LAST",
        collapsed(&left, spec.ignore_zero),
        collapsed(&right, spec.ignore_zero),
        columns.join(",\n    ")
    ))
}

fn resolve<'a>(catalog: &'a Catalog, table: &str, column: &str) -> Result<(&'a Table, String)> {
    let found = catalog
        .table(table)
        .ok_or_else(|| Error::Match(format!("the table {table} doesn't exist")))?;
    let column = found
        .column(column)
        .ok_or_else(|| Error::Match(format!("{} has no column {column}", found.name)))?;
    Ok((found, column.name.clone()))
}

/// The source prefix (`VSTobis`, `sharc`), or the whole table name when both tables
/// share it.
fn labels(left: &str, right: &str) -> (String, String) {
    let prefix = |name: &str| name.split('_').next().unwrap_or(name).to_owned();
    let (left_prefix, right_prefix) = (prefix(left), prefix(right));
    if left_prefix.eq_ignore_ascii_case(&right_prefix) {
        (left.to_owned(), right.to_owned())
    } else {
        (left_prefix, right_prefix)
    }
}

/// The side's rows with a normalized text key; rows sharing a key collapse into the first
/// imported one, and `matchduck_rows` says how many there were. Rows without a key stay.
fn collapsed(side: &Side, ignore_zero: bool) -> String {
    let key = key_expression(&quote_identifier(&side.key_column), ignore_zero);
    format!(
        "{alias} AS (\n    SELECT *, {key} AS matchduck_key,\n        \
         CASE WHEN matchduck_key IS NULL THEN 1 ELSE count(*) OVER (PARTITION BY matchduck_key) END AS matchduck_rows\n    \
         FROM {table}\n    \
         QUALIFY matchduck_key IS NULL OR row_number() OVER (PARTITION BY matchduck_key ORDER BY rowid) = 1\n)",
        alias = side.alias,
        table = quote_identifier(&side.table.name),
    )
}

/// The side's columns, then its row count. A column whose name the other table has too
/// gets the side's label in front, so both stay: `VSTobis_Strasse`, `sharc_Strasse`.
fn result_columns(side: &Side, other: &Side) -> Vec<String> {
    let mut columns: Vec<String> = side
        .table
        .columns
        .iter()
        .map(|column| {
            let name = if other.table.column(&column.name).is_some() {
                format!("{}_{}", side.label, column.name)
            } else {
                column.name.clone()
            };
            format!(
                "{}.{} AS {}",
                side.alias,
                quote_identifier(&column.name),
                quote_identifier(&name)
            )
        })
        .collect();
    columns.push(format!(
        "{}.matchduck_rows AS {}",
        side.alias,
        quote_identifier(&format!("{}_rows", side.label))
    ));
    columns
}

/// The key as trimmed text, NULL when empty (or `0`, with `ignore_zero`), so `123`,
/// ` 123 `, and a text `123` match. `column` is SQL, already quoted or qualified.
pub(crate) fn key_expression(column: &str, ignore_zero: bool) -> String {
    let key = format!("nullif(trim(CAST({column} AS VARCHAR)), '')");
    if ignore_zero {
        format!("nullif({key}, '0')")
    } else {
        key
    }
}

pub(crate) fn quote_literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use duckdb::Connection;

    fn database() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE VSTobis_Theater (TheaterID INTEGER, Theater VARCHAR, FFANr INTEGER, Strasse VARCHAR); \
                 INSERT INTO VSTobis_Theater VALUES (1, 'Union', 123, 'Hauptstr'), (2, 'Ohne Nummer', 0, 'x'), \
                     (3, 'Nur VS', 555, 'y'); \
                 CREATE TABLE sharc_saal (\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, Strasse VARCHAR, \
                     \"Kino FFA ID\" VARCHAR, \"Saal Name\" VARCHAR); \
                 INSERT INTO sharc_saal VALUES (10, 'Union Kino', 'Hauptstr. 1', ' 123 ', 'Saal 1'), \
                     (10, 'Union Kino', 'Hauptstr. 1', '123', 'Saal 2'), (20, 'Nur Sharc', 'Weg 2', '777', 'A'), \
                     (30, 'Ohne', '-', '-', 'S');",
            )
            .unwrap();
        connection
    }

    fn spec(join: JoinKind) -> MatchSpec {
        MatchSpec {
            left: "vstobis_theater".into(),
            left_column: "ffanr".into(),
            right: "sharc_saal".into(),
            right_column: "Kino FFA ID".into(),
            join,
            ignore_zero: true,
        }
    }

    fn rows(connection: &Connection, sql: &str) -> Vec<String> {
        let mut statement = connection
            .prepare(&format!(
                "SELECT concat_ws(' | ', match_key, found_in, Theater, \"Kino Name\", VSTobis_Strasse, \
                 sharc_Strasse, VSTobis_rows, sharc_rows) FROM ({sql})"
            ))
            .unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<duckdb::Result<_>>()
            .unwrap()
    }

    #[test]
    fn matches_on_normalized_keys_with_one_row_per_key() {
        let connection = database();
        let catalog = Catalog::read(&connection).unwrap();

        let all = match_sql(&catalog, &spec(JoinKind::All)).unwrap();
        let matches = match_sql(&catalog, &spec(JoinKind::Matches)).unwrap();
        let left = match_sql(&catalog, &spec(JoinKind::Left)).unwrap();

        assert_eq!(
            rows(&connection, &all),
            [
                "- | sharc | Ohne | - | 1",
                "123 | both | Union | Union Kino | Hauptstr | Hauptstr. 1 | 1 | 2",
                "555 | VSTobis | Nur VS | y | 1",
                "777 | sharc | Nur Sharc | Weg 2 | 1",
                "VSTobis | Ohne Nummer | x | 1",
            ]
        );
        assert_eq!(
            rows(&connection, &matches),
            ["123 | both | Union | Union Kino | Hauptstr | Hauptstr. 1 | 1 | 2"]
        );
        assert_eq!(rows(&connection, &left).len(), 3);
    }

    #[test]
    fn names_missing_tables_and_columns() {
        let connection = database();
        let catalog = Catalog::read(&connection).unwrap();
        let mut missing = spec(JoinKind::All);
        missing.right_column = "FFA".into();

        let error = match_sql(&catalog, &missing).unwrap_err();

        assert_eq!(error.to_string(), "sharc_saal has no column FFA");
    }
}

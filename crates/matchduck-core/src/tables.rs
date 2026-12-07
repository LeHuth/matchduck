//! The tables in the database, with their columns and row counts, for the sidebar.

use duckdb::Connection;
use serde::Serialize;

use crate::catalog::{Catalog, quote_identifier};
use crate::error::Result;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableInfo {
    pub name: String,
    pub rows: u64,
    pub columns: Vec<ColumnInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnInfo {
    pub name: String,
    pub data_type: String,
}

pub fn list_tables(connection: &Connection) -> Result<Vec<TableInfo>> {
    Catalog::read(connection)?
        .tables
        .into_iter()
        .map(|table| {
            Ok(TableInfo {
                rows: row_count(connection, &table.name)?,
                name: table.name,
                columns: table
                    .columns
                    .into_iter()
                    .map(|column| ColumnInfo {
                        name: column.name,
                        data_type: column.data_type,
                    })
                    .collect(),
            })
        })
        .collect()
}

/// Exact, and cheap for DuckDB tables; `duckdb_tables().estimated_size` is only an estimate.
pub fn row_count(connection: &Connection, table: &str) -> Result<u64> {
    let sql = format!("SELECT count(*) FROM {}", quote_identifier(table));
    let rows: i64 = connection.query_row(&sql, [], |row| row.get(0))?;
    Ok(rows.max(0) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_tables_with_columns_and_rows_but_no_views() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE Ort (OrtID INTEGER, Ort VARCHAR); \
                 INSERT INTO Ort VALUES (1, 'Achern'), (2, 'Abensberg'); \
                 CREATE TABLE adresse (AdresseID BIGINT); \
                 CREATE VIEW orte AS SELECT * FROM Ort;",
            )
            .unwrap();

        let tables = list_tables(&connection).unwrap();

        let summary: Vec<String> = tables
            .iter()
            .map(|table| {
                let columns: Vec<String> = table
                    .columns
                    .iter()
                    .map(|column| format!("{}:{}", column.name, column.data_type))
                    .collect();
                format!("{} {} {}", table.name, table.rows, columns.join(","))
            })
            .collect();
        assert_eq!(
            summary,
            [
                "adresse 0 AdresseID:BIGINT",
                "Ort 2 OrtID:INTEGER,Ort:VARCHAR"
            ]
        );
    }
}

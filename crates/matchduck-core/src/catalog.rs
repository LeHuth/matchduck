//! The user's tables and columns as DuckDB describes them: schema `main` of the open
//! database, base tables only. Names compare case-insensitively, as in DuckDB's SQL.

use duckdb::Connection;

use crate::error::Result;

pub struct Column {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    /// The default as SQL text, e.g. `5` or `now()`.
    pub default: Option<String>,
}

pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
}

impl Table {
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns
            .iter()
            .find(|column| column.name.eq_ignore_ascii_case(name))
    }
}

/// Sorted by name, ignoring case.
pub struct Catalog {
    pub tables: Vec<Table>,
}

impl Catalog {
    pub fn read(connection: &Connection) -> Result<Catalog> {
        let mut statement = connection.prepare(
            "SELECT table_name, column_name, data_type, is_nullable, column_default FROM duckdb_columns() \
             WHERE database_name = current_database() AND schema_name = 'main' AND NOT internal \
               AND table_name IN (SELECT table_name FROM duckdb_tables() \
                                  WHERE database_name = current_database() AND schema_name = 'main') \
             ORDER BY lower(table_name), column_index",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                Column {
                    name: row.get(1)?,
                    data_type: row.get(2)?,
                    nullable: row.get(3)?,
                    default: row.get(4)?,
                },
            ))
        })?;
        let mut tables: Vec<Table> = Vec::new();
        for row in rows {
            let (table, column) = row?;
            match tables.last_mut() {
                Some(last) if last.name == table => last.columns.push(column),
                _ => tables.push(Table {
                    name: table,
                    columns: vec![column],
                }),
            }
        }
        Ok(Catalog { tables })
    }

    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables
            .iter()
            .find(|table| table.name.eq_ignore_ascii_case(name))
    }
}

pub fn quote_identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

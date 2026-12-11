//! Where a list of cinemas comes from: one flat table with a column per field, such as a
//! SHARC sheet, or a VS dump, where the address hangs off `Theater.AdresseID → Adresse`
//! and the town off `Adresse.OrtID → Ort`. Each source reads as one `SELECT` with the same
//! text columns, and every FFA number goes through [`ffa_number`].

use serde::{Deserialize, Serialize};

use crate::catalog::{Catalog, Table, quote_identifier};
use crate::error::{Error, Result};
use crate::relations::{same_source, table_name_matches};

/// The columns every source reads as, in this order.
pub const COLUMNS: [&str; 6] = ["id", "name", "street", "postal_code", "city", "ffa"];

/// SQL for the characters `trim` removes: spaces, tabs, line breaks, and no-break spaces.
const WHITESPACE: &str = "' ' || chr(9) || chr(10) || chr(13) || chr(160)";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TheaterSource {
    /// One table with a column per field; `None` fields are unknown.
    Flat { table: String, columns: FlatColumns },
    /// A VS dump: Theater.AdresseID → Adresse.OrtID → Ort.
    Vs {
        theater: String,
        address: String,
        city: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlatColumns {
    pub id: String,
    pub name: String,
    pub ffa: String,
    pub street: Option<String>,
    pub postal_code: Option<String>,
    pub city: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FfaValue {
    /// Empty, `-`, or `0`.
    None,
    Number(u32),
    Invalid,
}

impl TheaterSource {
    /// The tables the source reads, in the order the definition names them.
    pub fn tables(&self) -> Vec<&str> {
        match self {
            TheaterSource::Flat { table, .. } => vec![table],
            TheaterSource::Vs {
                theater,
                address,
                city,
            } => vec![theater, address, city],
        }
    }

    /// The table that holds the cinemas themselves.
    pub fn main_table(&self) -> &str {
        match self {
            TheaterSource::Flat { table, .. } => table,
            TheaterSource::Vs { theater, .. } => theater,
        }
    }

    pub fn missing_tables(&self, catalog: &Catalog) -> Vec<String> {
        self.tables()
            .into_iter()
            .filter(|table| catalog.table(table).is_none())
            .map(str::to_owned)
            .collect()
    }

    /// A `SELECT` of the IDs, as [`select_sql`](Self::select_sql) reads them, of the theaters a
    /// VS dump flags as closed; `None` for a source without the `Geschlossen` column.
    pub fn closed_ids_sql(&self, catalog: &Catalog) -> Result<Option<String>> {
        let TheaterSource::Vs { theater, .. } = self else {
            return Ok(None);
        };
        let theater = table_named(catalog, theater)?;
        if theater.column("Geschlossen").is_none() {
            return Ok(None);
        }
        Ok(Some(format!(
            "SELECT {} FROM {} AS t WHERE lower(trim(CAST(t.{} AS VARCHAR))) IN ('true', '1')",
            text(&format!("t.{}", column_named(theater, "TheaterID")?)),
            quote_identifier(&theater.name),
            column_named(theater, "Geschlossen")?,
        )))
    }

    /// A `SELECT` of [`COLUMNS`] as trimmed text, NULL when empty, one row per source row.
    pub fn select_sql(&self, catalog: &Catalog) -> Result<String> {
        match self {
            TheaterSource::Flat { table, columns } => {
                let found = table_named(catalog, table)?;
                let required = |column: &str, what: &str| -> Result<String> {
                    if column.trim().is_empty() {
                        return Err(Error::Match(format!(
                            "Choose the column of {} that holds the {what}.",
                            found.name
                        )));
                    }
                    Ok(text(&format!("t.{}", column_named(found, column)?)))
                };
                let optional = |column: &Option<String>| -> Result<String> {
                    match column.as_deref().map(str::trim) {
                        None | Some("") => Ok("CAST(NULL AS VARCHAR)".to_owned()),
                        Some(column) => Ok(text(&format!("t.{}", column_named(found, column)?))),
                    }
                };
                let postal_code = match columns.postal_code.as_deref().map(str::trim) {
                    None | Some("") => optional(&None)?,
                    Some(column) => postal_code_text(found, column, "t")?,
                };
                let values = [
                    required(&columns.id, "cinema ID")?,
                    required(&columns.name, "cinema name")?,
                    optional(&columns.street)?,
                    postal_code,
                    optional(&columns.city)?,
                    required(&columns.ffa, "FFA number")?,
                ];
                Ok(format!(
                    "SELECT {} FROM {} AS t ORDER BY t.rowid",
                    select_list(&values),
                    quote_identifier(&found.name)
                ))
            }
            TheaterSource::Vs {
                theater,
                address,
                city,
            } => {
                let theater = table_named(catalog, theater)?;
                let address = table_named(catalog, address)?;
                let city = table_named(catalog, city)?;
                let t = |column| column_named(theater, column).map(|name| format!("t.{name}"));
                let a = |column| column_named(address, column).map(|name| format!("a.{name}"));
                let o = |column| column_named(city, column).map(|name| format!("o.{name}"));
                let values = [
                    text(&t("TheaterID")?),
                    text(&t("Theater")?),
                    text(&a("Strasse")?),
                    postal_code_text(address, "PLZ", "a")?,
                    text(&o("Ort")?),
                    text(&t("FFANr")?),
                ];
                Ok(format!(
                    "SELECT {} FROM {} AS t LEFT JOIN {} AS a ON {} = {} LEFT JOIN {} AS o ON {} = {} ORDER BY t.rowid",
                    select_list(&values),
                    quote_identifier(&theater.name),
                    quote_identifier(&address.name),
                    a("AdresseID")?,
                    t("AdresseID")?,
                    quote_identifier(&city.name),
                    o("OrtID")?,
                    a("OrtID")?,
                ))
            }
        }
    }
}

/// Reads an FFA number as a source wrote it. `1004.0` counts as `1004`, in case a sheet
/// column arrived as a number with a fraction.
pub fn ffa_number(text: &str) -> FfaValue {
    let text = text.trim_matches(|c: char| c.is_whitespace());
    if text.is_empty() || text == "-" {
        return FfaValue::None;
    }
    let digits = match text.split_once('.') {
        Some((whole, fraction)) if !fraction.is_empty() && fraction.bytes().all(|b| b == b'0') => {
            whole
        }
        Some(_) => return FfaValue::Invalid,
        None => text,
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return FfaValue::Invalid;
    }
    match digits.parse::<u32>() {
        Ok(0) => FfaValue::None,
        Ok(number) => FfaValue::Number(number),
        Err(_) => FfaValue::Invalid,
    }
}

/// A VS source when the table looks like a VS `Theater` table and the `Adresse` and `Ort`
/// tables exist, else a flat source with the columns whose names fit; a field without a
/// fitting column is left empty.
pub fn suggest(catalog: &Catalog, table: &str) -> Result<TheaterSource> {
    let found = table_named(catalog, table)?;
    let is_vs_theater = ["TheaterID", "FFANr", "AdresseID"]
        .iter()
        .all(|column| found.column(column).is_some());
    if is_vs_theater
        && let (Some(address), Some(city)) = (
            related_table(catalog, found, "Adresse", "AdresseID"),
            related_table(catalog, found, "Ort", "OrtID"),
        )
    {
        return Ok(TheaterSource::Vs {
            theater: found.name.clone(),
            address,
            city,
        });
    }
    let pick = |candidates: &[&str]| -> Option<String> {
        candidates.iter().find_map(|candidate| {
            found
                .columns
                .iter()
                .find(|column| loose_name(&column.name) == loose_name(candidate))
                .map(|column| column.name.clone())
        })
    };
    Ok(TheaterSource::Flat {
        table: found.name.clone(),
        columns: FlatColumns {
            id: pick(&["Kino ID", "TheaterID", "ID"]).unwrap_or_default(),
            name: pick(&["Kino Name", "Theater", "Name"]).unwrap_or_default(),
            ffa: pick(&["FFA ID", "Kino FFA ID", "FFANr", "FFA"]).unwrap_or_default(),
            street: pick(&["Straße", "Strasse", "Street"]),
            postal_code: pick(&["PLZ", "Postleitzahl", "Zip"]),
            city: pick(&["Stadt", "Ort", "City"]),
        },
    })
}

/// A table named `stem` or with `stem` as one `_` part that has `key`; one from the same
/// source as `theater` wins.
fn related_table(catalog: &Catalog, theater: &Table, stem: &str, key: &str) -> Option<String> {
    let candidates: Vec<&Table> = catalog
        .tables
        .iter()
        .filter(|table| {
            !table.name.eq_ignore_ascii_case(&theater.name)
                && table_name_matches(&table.name, stem)
                && table.column(key).is_some()
        })
        .collect();
    candidates
        .iter()
        .find(|table| same_source(&table.name, &theater.name))
        .or(candidates.first())
        .map(|table| table.name.clone())
}

fn loose_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace() && *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

pub(crate) fn table_named<'a>(catalog: &'a Catalog, table: &str) -> Result<&'a Table> {
    catalog.table(table).ok_or_else(|| {
        Error::Match(format!(
            "The table {table} doesn't exist. Import it, or choose another table."
        ))
    })
}

/// The column's quoted name as the catalog spells it.
pub(crate) fn column_named(table: &Table, column: &str) -> Result<String> {
    table
        .column(column)
        .map(|found| quote_identifier(&found.name))
        .ok_or_else(|| {
            Error::Match(format!(
                "{} has no column {column}. Choose another column, or import the table again.",
                table.name
            ))
        })
}

/// The column as trimmed text, NULL when empty, as every source reads its values.
pub(crate) fn text(column: &str) -> String {
    format!("nullif(trim(CAST({column} AS VARCHAR), {WHITESPACE}), '')")
}

/// The postal code column as [`text`]. A column that a file import typed as a whole number has
/// lost the leading zero of the German codes 01000 to 09999, so a 4-digit number gets it back.
fn postal_code_text(table: &Table, column: &str, alias: &str) -> Result<String> {
    let name = format!("{alias}.{}", column_named(table, column)?);
    let data_type = table.column(column).map(|found| found.data_type.to_ascii_uppercase());
    let whole_number = data_type.is_some_and(|data_type| data_type.ends_with("INT") || data_type == "INTEGER");
    if !whole_number {
        return Ok(text(&name));
    }
    Ok(format!(
        "CASE WHEN {name} BETWEEN 1000 AND 9999 THEN '0' || CAST({name} AS VARCHAR) ELSE CAST({name} AS VARCHAR) END"
    ))
}

fn select_list(values: &[String; 6]) -> String {
    values
        .iter()
        .zip(COLUMNS)
        .map(|(value, name)| format!("{value} AS {name}"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use duckdb::Connection;

    const VS: &str = "CREATE TABLE tobis_dbo_Theater_2026_12_07_123050 (TheaterID INTEGER, Theater VARCHAR, \
            AdresseID INTEGER, FFANr INTEGER); \
         INSERT INTO tobis_dbo_Theater_2026_12_07_123050 VALUES (1, ' EM ', 1, 1004), (2, 'Kino', 0, 0), (3, 'Wanderkino', 9, 77); \
         CREATE TABLE tobis_dbo_Adresse_2026_12_07_123050 (AdresseID INTEGER, Strasse VARCHAR, PLZ VARCHAR, OrtID INTEGER); \
         INSERT INTO tobis_dbo_Adresse_2026_12_07_123050 VALUES (0, '<ohne>', '', 0), (1, 'Bolzstr. 4' || chr(9), '70173', 1); \
         CREATE TABLE tobis_dbo_Ort_2026_12_07_123050 (OrtID INTEGER, Ort VARCHAR); \
         INSERT INTO tobis_dbo_Ort_2026_12_07_123050 VALUES (0, '<ohne Ort>'), (1, 'Stuttgart'); \
         CREATE TABLE other_dbo_Adresse (AdresseID INTEGER, Strasse VARCHAR, PLZ VARCHAR, OrtID INTEGER); \
         CREATE TABLE Ort (OrtID INTEGER, Ort VARCHAR);";

    const SHARC: &str = "CREATE TABLE sharc_2026_12_03_FFA_SHARC_kino_ffanr (\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, \
            \"Straße\" VARCHAR, Stadt VARCHAR, \"FFA ID\" VARCHAR); \
         INSERT INTO sharc_2026_12_03_FFA_SHARC_kino_ffanr VALUES (10, 'Gloria', chr(9) || 'Bolzstr. 4', 'Stuttgart ', ' 1005 '), \
             (11, 'Ohne', '', 'Ulm', '-'); \
         CREATE TABLE sharc_2026_12_03_FFA_SHARC_saal_ffanr (\"Kino ID\" INTEGER, \"Kino Name\" VARCHAR, Strasse VARCHAR, \
            Stadt VARCHAR, \"Kino FFA ID\" INTEGER, \"Saal Name\" VARCHAR, \"Saal FFA ID\" INTEGER, \"Saal EDI\" VARCHAR);";

    fn database(sql: &str) -> (Connection, Catalog) {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(sql).unwrap();
        let catalog = Catalog::read(&connection).unwrap();
        (connection, catalog)
    }

    fn rows(connection: &Connection, sql: &str) -> Vec<String> {
        let mut statement = connection
            .prepare(&format!(
                "SELECT concat_ws(' | ', coalesce(id, '∅'), coalesce(name, '∅'), coalesce(street, '∅'), \
                 coalesce(postal_code, '∅'), coalesce(city, '∅'), coalesce(ffa, '∅')) FROM ({sql})"
            ))
            .unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<duckdb::Result<_>>()
            .unwrap()
    }

    fn vs() -> TheaterSource {
        TheaterSource::Vs {
            theater: "tobis_dbo_theater_2026_12_07_123050".into(),
            address: "tobis_dbo_Adresse_2026_12_07_123050".into(),
            city: "tobis_dbo_Ort_2026_12_07_123050".into(),
        }
    }

    fn kino_sheet() -> TheaterSource {
        TheaterSource::Flat {
            table: "sharc_2026_12_03_FFA_SHARC_kino_ffanr".into(),
            columns: FlatColumns {
                id: "Kino ID".into(),
                name: "Kino Name".into(),
                ffa: "FFA ID".into(),
                street: Some("Straße".into()),
                postal_code: None,
                city: Some("Stadt".into()),
            },
        }
    }

    #[test]
    fn select_sql_joins_a_vs_dump_and_trims_every_value() {
        let (connection, catalog) = database(VS);

        let sql = vs().select_sql(&catalog).unwrap();

        assert_eq!(
            rows(&connection, &sql),
            [
                "1 | EM | Bolzstr. 4 | 70173 | Stuttgart | 1004",
                "2 | Kino | <ohne> | ∅ | <ohne Ort> | 0",
                "3 | Wanderkino | ∅ | ∅ | ∅ | 77",
            ]
        );
    }

    #[test]
    fn select_sql_reads_a_flat_table_with_unknown_fields_as_null() {
        let (connection, catalog) = database(SHARC);

        let sql = kino_sheet().select_sql(&catalog).unwrap();

        assert_eq!(
            rows(&connection, &sql),
            [
                "10 | Gloria | Bolzstr. 4 | ∅ | Stuttgart | 1005",
                "11 | Ohne | ∅ | ∅ | Ulm | -",
            ]
        );
    }

    #[test]
    fn select_sql_gives_a_postal_code_imported_as_a_number_its_leading_zero_back() {
        let (connection, catalog) = database(
            "CREATE TABLE openair (nr VARCHAR, name VARCHAR, plz INTEGER); \
             INSERT INTO openair VALUES ('1000001', 'Filmnächte', 9456), ('1000002', 'Mainlände', 97246), ('1000003', 'Ohne', NULL);",
        );
        let source = TheaterSource::Flat {
            table: "openair".to_owned(),
            columns: FlatColumns {
                id: "nr".to_owned(),
                name: "name".to_owned(),
                ffa: "nr".to_owned(),
                street: None,
                postal_code: Some("PLZ".to_owned()),
                city: None,
            },
        };

        let sql = source.select_sql(&catalog).unwrap();

        assert_eq!(
            rows(&connection, &sql),
            [
                "1000001 | Filmnächte | ∅ | 09456 | ∅ | 1000001",
                "1000002 | Mainlände | ∅ | 97246 | ∅ | 1000002",
                "1000003 | Ohne | ∅ | ∅ | ∅ | 1000003",
            ]
        );
    }

    #[test]
    fn select_sql_names_a_missing_column_or_table() {
        let (_, catalog) = database(&format!("{VS} {SHARC}"));
        let TheaterSource::Flat { table, mut columns } = kino_sheet() else {
            unreachable!()
        };
        columns.city = Some("Ort".into());
        let flat = TheaterSource::Flat { table, columns };
        let vs_without_ort = TheaterSource::Vs {
            theater: "tobis_dbo_Theater_2026_12_07_123050".into(),
            address: "tobis_dbo_Adresse_2026_12_07_123050".into(),
            city: "tobis_dbo_Theater_2026_12_07_123050".into(),
        };
        let missing = TheaterSource::Vs {
            theater: "tobis_Theater".into(),
            address: "x".into(),
            city: "y".into(),
        };

        let errors: Vec<String> = [flat, vs_without_ort, missing]
            .iter()
            .map(|source| source.select_sql(&catalog).unwrap_err().to_string())
            .collect();

        assert_eq!(
            errors,
            [
                "sharc_2026_12_03_FFA_SHARC_kino_ffanr has no column Ort. Choose another column, or import the table again.",
                "tobis_dbo_Theater_2026_12_07_123050 has no column Ort. Choose another column, or import the table again.",
                "The table tobis_Theater doesn't exist. Import it, or choose another table.",
            ]
        );
    }

    #[test]
    fn suggest_finds_the_vs_tables_of_the_same_source_and_maps_sharc_sheets() {
        let (_, catalog) = database(&format!("{VS} {SHARC}"));

        let theater = suggest(&catalog, "TOBIS_dbo_Theater_2026_12_07_123050").unwrap();
        let kino = suggest(&catalog, "sharc_2026_12_03_FFA_SHARC_kino_ffanr").unwrap();
        let saal = suggest(&catalog, "sharc_2026_12_03_FFA_SHARC_saal_ffanr").unwrap();

        assert_eq!(
            theater,
            TheaterSource::Vs {
                theater: "tobis_dbo_Theater_2026_12_07_123050".into(),
                address: "tobis_dbo_Adresse_2026_12_07_123050".into(),
                city: "tobis_dbo_Ort_2026_12_07_123050".into(),
            }
        );
        assert_eq!(kino, kino_sheet());
        assert_eq!(
            saal,
            TheaterSource::Flat {
                table: "sharc_2026_12_03_FFA_SHARC_saal_ffanr".into(),
                columns: FlatColumns {
                    id: "Kino ID".into(),
                    name: "Kino Name".into(),
                    ffa: "Kino FFA ID".into(),
                    street: Some("Strasse".into()),
                    postal_code: None,
                    city: Some("Stadt".into()),
                },
            }
        );
    }

    #[test]
    fn suggest_falls_back_to_a_flat_source_without_the_address_tables() {
        let (_, catalog) = database(
            "CREATE TABLE Theater (TheaterID INTEGER, Theater VARCHAR, AdresseID INTEGER, FFANr INTEGER, \
             post_leitzahl VARCHAR);",
        );

        let suggested = suggest(&catalog, "theater").unwrap();

        assert_eq!(
            serde_json::to_string(&suggested).unwrap(),
            r#"{"kind":"flat","table":"Theater","columns":{"id":"TheaterID","name":"Theater","ffa":"FFANr","street":null,"postalCode":"post_leitzahl","city":null}}"#
        );
    }

    #[test]
    fn sources_read_from_json_in_camel_case() {
        let source: TheaterSource = serde_json::from_str(
            r#"{"kind":"vs","theater":"T","address":"A","city":"O"}"#,
        )
        .unwrap();
        assert_eq!(
            source,
            TheaterSource::Vs {
                theater: "T".into(),
                address: "A".into(),
                city: "O".into()
            }
        );
    }

    #[test]
    fn ffa_number_reads_numbers_and_rejects_anything_else() {
        let cases = [
            ("", FfaValue::None),
            ("-", FfaValue::None),
            ("0", FfaValue::None),
            (" 1004 ", FfaValue::Number(1004)),
            ("\t1004\t", FfaValue::Number(1004)),
            ("1004.0", FfaValue::Number(1004)),
            ("1000495", FfaValue::Number(1000495)),
            ("12a", FfaValue::Invalid),
            ("4-2-2", FfaValue::Invalid),
            ("1004.5", FfaValue::Invalid),
            ("-4", FfaValue::Invalid),
            ("99999999999", FfaValue::Invalid),
        ];
        for (text, expected) in cases {
            assert_eq!(ffa_number(text), expected, "{text:?}");
        }
    }

    #[test]
    fn closed_ids_sql_reads_the_closed_flag_of_a_vs_dump_as_boolean_number_or_text() {
        let (_, catalog) = database(VS);
        assert_eq!(vs().closed_ids_sql(&catalog).unwrap(), None);
        assert_eq!(kino_sheet().closed_ids_sql(&catalog).unwrap(), None);

        for (kind, yes, no) in [("BOOLEAN", "true", "false"), ("INTEGER", "1", "0"), ("VARCHAR", "'True'", "'false'")] {
            let (connection, catalog) = database(&format!(
                "{VS} ALTER TABLE tobis_dbo_Theater_2026_12_07_123050 ADD COLUMN geschlossen {kind}; \
                 UPDATE tobis_dbo_Theater_2026_12_07_123050 SET geschlossen = CASE WHEN TheaterID = 2 THEN {yes} ELSE {no} END;"
            ));
            let sql = vs().closed_ids_sql(&catalog).unwrap().unwrap();
            let mut statement = connection.prepare(&sql).unwrap();
            let ids: Vec<String> = statement
                .query_map([], |row| row.get(0))
                .unwrap()
                .collect::<duckdb::Result<_>>()
                .unwrap();
            assert_eq!(ids, ["2"], "{kind}");
        }
    }
}

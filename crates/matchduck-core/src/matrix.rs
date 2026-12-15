//! The matching matrix: which theater ID of each customer belongs to which SHARC Kino ID.
//! Pairs come from matching a SHARC table and a customer table on a key such as the FFA
//! number. They're built from the raw rows, not from a collapsed match result, so that
//! no pair silently wins over another. A SHARC cinema may pair with several theaters of a
//! customer, such as an old and a new record of one cinema; the matrix shows them all. A
//! theater that matches several SHARC cinemas waits in `matchduck_unresolved` with the reason. A customer that has a fill run can be paired by the
//! numbers of the fill instead of its own table's. The view `matching_matrix` shows one row
//! per SHARC Kino ID and one column per customer.

use duckdb::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::catalog::{Catalog, Table, quote_identifier};
use crate::database::in_transaction;
use crate::error::{Error, Result};
use crate::fill::{self, FILL_TABLE, RESULT_VIEW};
use crate::matching::{key_expression, quote_literal};

const MATCHES_TABLE: &str = "matchduck_matches";
const UNRESOLVED_TABLE: &str = "matchduck_unresolved";
const MATRIX_VIEW: &str = "matching_matrix";
/// The customer theater IDs of one pairing, as the matrix shows them: by number, then as text.
const THEATER_IDS: &str = "string_agg(customer_theater_id, ', ' \
     ORDER BY TRY_CAST(customer_theater_id AS BIGINT) NULLS LAST, customer_theater_id)";

/// Each SHARC cinema that pairs with several theaters of one customer.
fn several_theaters_sql() -> String {
    format!(
        "SELECT customer, sharc_kino_id, {THEATER_IDS} AS customer_theater_ids FROM {MATCHES_TABLE} \
         GROUP BY customer, sharc_kino_id HAVING count(*) > 1"
    )
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SharcSide {
    Left,
    Right,
}

/// A customer's tables and fields, as the Query page's match used them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerSource {
    pub customer: String,
    pub left: String,
    pub left_key: String,
    pub right: String,
    pub right_key: String,
    pub ignore_zero: bool,
    pub sharc_side: SharcSide,
    pub sharc_id_column: String,
    pub customer_id_column: String,
}

/// A customer that has a fill run, and the SHARC table its theaters pair with.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FillSource {
    pub customer: String,
    pub sharc_table: String,
    pub sharc_key: String,
    pub sharc_id_column: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerSummary {
    pub customer: String,
    pub pairs: u64,
    pub unresolved: u64,
    /// SHARC cinemas paired with more than one of the customer's theaters.
    pub several_theaters: u64,
    pub matched_by: String,
    pub matched_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unresolved {
    pub customer: String,
    pub sharc_kino_id: String,
    pub customer_theater_id: String,
    pub reason: String,
}

/// A SHARC cinema paired with several theaters of one customer; the IDs as the matrix shows them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeveralTheaters {
    pub customer: String,
    pub sharc_kino_id: String,
    pub customer_theater_ids: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixOverview {
    pub customers: Vec<CustomerSummary>,
    pub unresolved: Vec<Unresolved>,
    pub several_theaters: Vec<SeveralTheaters>,
}

/// One side of the pairing: its table, the key it matches on, and the ID it contributes.
struct Pairing<'a> {
    table: &'a Table,
    key: String,
    id: String,
}

/// Replaces the customer's pairs and unresolved candidates with the ones the tables give
/// now, so importing a new export and adding it again refreshes the customer.
pub fn add_customer(connection: &Connection, source: &CustomerSource) -> Result<CustomerSummary> {
    let customer = source.customer.trim();
    if customer.is_empty() {
        return Err(Error::Match(
            "give the customer a name, such as Tobis".to_owned(),
        ));
    }
    let catalog = Catalog::read(connection)?;
    let left = pairing(&catalog, &source.left, &source.left_key)?;
    let right = pairing(&catalog, &source.right, &source.right_key)?;
    let (mut sharc, mut theirs) = match source.sharc_side {
        SharcSide::Left => (left, right),
        SharcSide::Right => (right, left),
    };
    sharc.id = column(sharc.table, &source.sharc_id_column)?;
    theirs.id = column(theirs.table, &source.customer_id_column)?;
    let matched_by = format!(
        "{}.{} = {}.{}",
        theirs.table.name, theirs.key, sharc.table.name, sharc.key
    );
    replace_pairs(connection, customer, &matched_by, &pairs_sql(&sharc, &theirs, source.ignore_zero))
}

/// Pairs the customer's theaters by the number each has after the fill: its own, or else the
/// one in `matchduck_fill_result`.
pub fn add_from_fill(connection: &Connection, source: &FillSource) -> Result<CustomerSummary> {
    let name = source.customer.trim();
    let customer = fill::customers_with_run(connection)?
        .into_iter()
        .find(|known| known.eq_ignore_ascii_case(name))
        .ok_or_else(|| {
            Error::Match(format!("There is no fill run for {name}. Run the fill, then add it to the matrix."))
        })?;
    let catalog = Catalog::read(connection)?;
    let mut sharc = pairing(&catalog, &source.sharc_table, &source.sharc_key)?;
    sharc.id = column(sharc.table, &source.sharc_id_column)?;
    let matched_by = format!("fill of {customer} = {}.{}", sharc.table.name, sharc.key);
    replace_pairs(connection, &customer, &matched_by, &fill_pairs_sql(&sharc, &customer))
}

/// Replaces the customer's pairs and unresolved candidates with those of `pairs`, a `SELECT`
/// of distinct `sharc_kino_id` and `customer_theater_id`.
fn replace_pairs(connection: &Connection, customer: &str, matched_by: &str, pairs: &str) -> Result<CustomerSummary> {
    in_transaction(connection, || {
        ensure_tables(connection)?;
        connection.execute_batch(&candidates_sql(pairs))?;
        let any: bool = connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM matchduck_candidates)", [], |row| row.get(0),
        )?;
        if !any {
            return Err(Error::Match(format!("{customer} has no pairs")));
        }
        connection.execute(
            &format!("DELETE FROM {MATCHES_TABLE} WHERE lower(customer) = lower(?)"),
            params![customer],
        )?;
        connection.execute(
            &format!("DELETE FROM {UNRESOLVED_TABLE} WHERE lower(customer) = lower(?)"),
            params![customer],
        )?;
        connection.execute(
            &format!(
                "INSERT INTO {MATCHES_TABLE} (sharc_kino_id, customer, customer_theater_id, matched_by) \
                 SELECT sharc_kino_id, ?, customer_theater_id, ? FROM matchduck_candidates \
                 WHERE per_customer = 1"
            ),
            params![customer, matched_by],
        )?;
        connection.execute(
            &format!(
                "INSERT INTO {UNRESOLVED_TABLE} (sharc_kino_id, customer, customer_theater_id, reason, matched_by) \
                 SELECT sharc_kino_id, ?, customer_theater_id, \
                     CASE WHEN per_sharc > 1 \
                              THEN 'both IDs match more than one cinema on the other side' \
                          ELSE ? || ' theater ' || customer_theater_id || ' matches ' || per_customer || ' SHARC cinemas' END, \
                     ? \
                 FROM matchduck_candidates WHERE per_customer > 1"
            ),
            params![customer, customer, matched_by],
        )?;
        connection.execute_batch("DROP TABLE matchduck_candidates")?;
        refresh_view(connection)?;
        overview(connection)?
            .customers
            .into_iter()
            .find(|summary| summary.customer.eq_ignore_ascii_case(customer))
            .ok_or_else(|| Error::Match(format!("{customer} has no pairs")))
    })
}

pub fn remove_customer(connection: &Connection, customer: &str) -> Result<MatrixOverview> {
    if !tables_exist(connection)? {
        return overview(connection);
    }
    in_transaction(connection, || {
        for table in [MATCHES_TABLE, UNRESOLVED_TABLE] {
            connection.execute(
                &format!("DELETE FROM {table} WHERE lower(customer) = lower(?)"),
                params![customer],
            )?;
        }
        refresh_view(connection)?;
        overview(connection)
    })
}

/// Empty until the first customer is added; reading creates nothing.
pub fn overview(connection: &Connection) -> Result<MatrixOverview> {
    if !tables_exist(connection)? {
        return Ok(MatrixOverview {
            customers: Vec::new(),
            unresolved: Vec::new(),
            several_theaters: Vec::new(),
        });
    }
    let mut statement = connection.prepare(&format!(
        "WITH pairs AS (SELECT customer, count(*) AS pairs, any_value(matched_by) AS matched_by, \
                               max(matched_at) AS matched_at FROM {MATCHES_TABLE} GROUP BY customer), \
              open AS (SELECT customer, count(*) AS unresolved, any_value(matched_by) AS matched_by, \
                              max(matched_at) AS matched_at FROM {UNRESOLVED_TABLE} GROUP BY customer), \
              several AS (SELECT customer, count(*) AS several FROM ({several}) GROUP BY customer) \
         SELECT coalesce(pairs.customer, open.customer), coalesce(pairs.pairs, 0), coalesce(open.unresolved, 0), \
                coalesce(several.several, 0), coalesce(pairs.matched_by, open.matched_by), \
                strftime(coalesce(pairs.matched_at, open.matched_at), '%Y-%m-%d %H:%M') \
         FROM pairs FULL JOIN open ON pairs.customer = open.customer \
              LEFT JOIN several ON several.customer = pairs.customer ORDER BY 1",
        several = several_theaters_sql(),
    ))?;
    let customers = statement
        .query_map([], |row| {
            Ok(CustomerSummary {
                customer: row.get(0)?,
                pairs: row.get::<_, i64>(1)?.max(0) as u64,
                unresolved: row.get::<_, i64>(2)?.max(0) as u64,
                several_theaters: row.get::<_, i64>(3)?.max(0) as u64,
                matched_by: row.get(4)?,
                matched_at: row.get(5)?,
            })
        })?
        .collect::<duckdb::Result<Vec<_>>>()?;
    let mut statement = connection.prepare(&format!(
        "SELECT customer, sharc_kino_id, customer_theater_id, reason FROM {UNRESOLVED_TABLE} \
         ORDER BY customer, TRY_CAST(sharc_kino_id AS BIGINT) NULLS LAST, sharc_kino_id, customer_theater_id"
    ))?;
    let unresolved = statement
        .query_map([], |row| {
            Ok(Unresolved {
                customer: row.get(0)?,
                sharc_kino_id: row.get(1)?,
                customer_theater_id: row.get(2)?,
                reason: row.get(3)?,
            })
        })?
        .collect::<duckdb::Result<Vec<_>>>()?;
    let mut statement = connection.prepare(&format!(
        "{} ORDER BY customer, TRY_CAST(sharc_kino_id AS BIGINT) NULLS LAST, sharc_kino_id",
        several_theaters_sql()
    ))?;
    let several_theaters = statement
        .query_map([], |row| {
            Ok(SeveralTheaters {
                customer: row.get(0)?,
                sharc_kino_id: row.get(1)?,
                customer_theater_ids: row.get(2)?,
            })
        })?
        .collect::<duckdb::Result<Vec<_>>>()?;
    Ok(MatrixOverview {
        customers,
        unresolved,
        several_theaters,
    })
}

fn pairing<'a>(catalog: &'a Catalog, table: &str, key: &str) -> Result<Pairing<'a>> {
    let found = catalog
        .table(table)
        .ok_or_else(|| Error::Match(format!("the table {table} doesn't exist")))?;
    Ok(Pairing {
        key: column(found, key)?,
        table: found,
        id: String::new(),
    })
}

fn column(table: &Table, name: &str) -> Result<String> {
    table
        .column(name)
        .map(|column| column.name.clone())
        .ok_or_else(|| Error::Match(format!("{} has no column {name}", table.name)))
}

/// Every distinct (SHARC Kino ID, customer theater ID) pair whose rows share a key. One
/// SHARC cinema with several screens is one pair.
fn pairs_sql(sharc: &Pairing, theirs: &Pairing, ignore_zero: bool) -> String {
    let sharc_id = format!("s.{}", quote_identifier(&sharc.id));
    let their_id = format!("c.{}", quote_identifier(&theirs.id));
    format!(
        "SELECT DISTINCT trim(CAST({sharc_id} AS VARCHAR)) AS sharc_kino_id, \
                         trim(CAST({their_id} AS VARCHAR)) AS customer_theater_id \
         FROM {sharc_table} AS s JOIN {their_table} AS c ON {sharc_key} = {their_key} \
         WHERE nullif(trim(CAST({sharc_id} AS VARCHAR)), '') IS NOT NULL \
           AND nullif(trim(CAST({their_id} AS VARCHAR)), '') IS NOT NULL",
        sharc_table = quote_identifier(&sharc.table.name),
        their_table = quote_identifier(&theirs.table.name),
        sharc_key = key_expression(&format!("s.{}", quote_identifier(&sharc.key)), ignore_zero),
        their_key = key_expression(&format!("c.{}", quote_identifier(&theirs.key)), ignore_zero),
    )
}

/// Like [`pairs_sql`], with the customer's theaters and numbers from the fill. The numbers
/// compare as numbers, so a SHARC `1004.0` pairs with 1004.
fn fill_pairs_sql(sharc: &Pairing, customer: &str) -> String {
    let sharc_id = format!("s.{}", quote_identifier(&sharc.id));
    format!(
        "SELECT DISTINCT trim(CAST({sharc_id} AS VARCHAR)) AS sharc_kino_id, c.theater_id AS customer_theater_id \
         FROM {sharc_table} AS s \
         JOIN (SELECT f.theater_id, coalesce(f.current_ffa, r.ffa_nr) AS ffa_nr \
               FROM {FILL_TABLE} AS f LEFT JOIN {RESULT_VIEW} AS r \
                   ON lower(r.customer) = lower(f.customer) AND r.theater_id = f.theater_id \
               WHERE lower(f.customer) = lower({customer})) AS c \
             ON TRY_CAST({sharc_key} AS DOUBLE) = c.ffa_nr \
         WHERE nullif(trim(CAST({sharc_id} AS VARCHAR)), '') IS NOT NULL",
        sharc_table = quote_identifier(&sharc.table.name),
        sharc_key = key_expression(&format!("s.{}", quote_identifier(&sharc.key)), true),
        customer = quote_literal(customer),
    )
}

/// The pairs, with how many pairs each ID is part of.
fn candidates_sql(pairs: &str) -> String {
    format!(
        "CREATE TEMP TABLE matchduck_candidates AS \
         WITH pairs AS ({pairs}) \
         SELECT *, count(*) OVER (PARTITION BY sharc_kino_id) AS per_sharc, \
                   count(*) OVER (PARTITION BY customer_theater_id) AS per_customer \
         FROM pairs"
    )
}

fn tables_exist(connection: &Connection) -> Result<bool> {
    let count: i64 = connection.query_row(
        "SELECT count(*) FROM duckdb_tables() \
         WHERE database_name = current_database() AND schema_name = 'main' AND table_name IN (?, ?)",
        params![MATCHES_TABLE, UNRESOLVED_TABLE],
        |row| row.get(0),
    )?;
    Ok(count == 2)
}

/// IDs are stored as text, so any customer's IDs fit, whatever their type. `matched_at` is
/// UTC: the bundled DuckDB has no ICU, which time zones would need.
fn ensure_tables(connection: &Connection) -> Result<()> {
    connection.execute_batch(&format!(
        "CREATE TABLE IF NOT EXISTS {MATCHES_TABLE} ( \
             sharc_kino_id VARCHAR NOT NULL, customer VARCHAR NOT NULL, customer_theater_id VARCHAR NOT NULL, \
             matched_by VARCHAR NOT NULL, matched_at TIMESTAMP NOT NULL DEFAULT CAST(now() AS TIMESTAMP)); \
         CREATE TABLE IF NOT EXISTS {UNRESOLVED_TABLE} ( \
             sharc_kino_id VARCHAR NOT NULL, customer VARCHAR NOT NULL, customer_theater_id VARCHAR NOT NULL, \
             reason VARCHAR NOT NULL, matched_by VARCHAR NOT NULL, matched_at TIMESTAMP NOT NULL DEFAULT CAST(now() AS TIMESTAMP));"
    ))?;
    Ok(())
}

/// One column per customer, in name order; a SHARC cinema with several theaters lists them all.
fn refresh_view(connection: &Connection) -> Result<()> {
    let mut statement = connection.prepare(&format!(
        "SELECT DISTINCT customer FROM {MATCHES_TABLE} ORDER BY lower(customer)"
    ))?;
    let customers = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<duckdb::Result<Vec<_>>>()?;
    let columns: String = customers
        .iter()
        .map(|customer| {
            format!(
                ", {THEATER_IDS} FILTER (WHERE customer = {}) AS {}",
                quote_literal(customer),
                quote_identifier(customer)
            )
        })
        .collect();
    connection.execute_batch(&format!(
        "CREATE OR REPLACE VIEW {MATRIX_VIEW} AS \
         SELECT sharc_kino_id{columns} FROM {MATCHES_TABLE} GROUP BY sharc_kino_id \
         ORDER BY TRY_CAST(sharc_kino_id AS BIGINT) NULLS LAST, sharc_kino_id"
    ))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE sharc_saal (\"Kino ID\" INTEGER, \"Kino FFA ID\" INTEGER, \"Saal Name\" VARCHAR); \
                 INSERT INTO sharc_saal VALUES (10, 123, 'Saal 1'), (10, 123, 'Saal 2'), (20, 456, 'A'), \
                     (30, 789, 'A'), (40, 789, 'B'), (50, 0, 'A'); \
                 CREATE TABLE tobis_Theater (TheaterID INTEGER, FFANr VARCHAR); \
                 INSERT INTO tobis_Theater VALUES (1, '123'), (2, '456'), (3, '456'), (4, '789'), (5, '0'), (6, '999');",
            )
            .unwrap();
        connection
    }

    fn source(customer: &str) -> CustomerSource {
        CustomerSource {
            customer: customer.into(),
            left: "tobis_Theater".into(),
            left_key: "FFANr".into(),
            right: "sharc_saal".into(),
            right_key: "Kino FFA ID".into(),
            ignore_zero: true,
            sharc_side: SharcSide::Right,
            sharc_id_column: "Kino ID".into(),
            customer_id_column: "TheaterID".into(),
        }
    }

    fn texts(connection: &Connection, sql: &str) -> Vec<String> {
        let mut statement = connection.prepare(sql).unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<duckdb::Result<_>>()
            .unwrap()
    }

    #[test]
    fn pairs_a_sharc_cinema_with_all_its_theaters_and_lists_ambiguous_ones() {
        let connection = database();

        let summary = add_customer(&connection, &source("Tobis")).unwrap();

        assert_eq!(
            (summary.pairs, summary.unresolved, summary.several_theaters),
            (3, 2, 1)
        );
        assert_eq!(
            summary.matched_by,
            "tobis_Theater.FFANr = sharc_saal.Kino FFA ID"
        );
        assert_eq!(
            texts(
                &connection,
                "SELECT sharc_kino_id || '=' || \"Tobis\" FROM matching_matrix"
            ),
            ["10=1", "20=2, 3"]
        );
        let matrix = overview(&connection).unwrap();
        let several: Vec<String> = matrix
            .several_theaters
            .iter()
            .map(|pairing| {
                format!(
                    "{} {} {}",
                    pairing.customer, pairing.sharc_kino_id, pairing.customer_theater_ids
                )
            })
            .collect();
        assert_eq!(several, ["Tobis 20 2, 3"]);
        let reasons: Vec<String> = matrix
            .unresolved
            .into_iter()
            .map(|open| {
                format!(
                    "{} {} {}",
                    open.sharc_kino_id, open.customer_theater_id, open.reason
                )
            })
            .collect();
        assert_eq!(
            reasons,
            [
                "30 4 Tobis theater 4 matches 2 SHARC cinemas",
                "40 4 Tobis theater 4 matches 2 SHARC cinemas",
            ]
        );
    }

    #[test]
    fn empty_refresh_preserves_matches_and_unresolved_candidates() {
        let connection = database();
        let customer = source("Tobis");
        add_customer(&connection, &customer).unwrap();
        connection.execute_batch("UPDATE tobis_Theater SET FFANr = '999'").unwrap();
        let error = add_customer(&connection, &customer).err().unwrap();
        assert!(error.to_string().contains("Tobis has no pairs"));
        assert_eq!(texts(&connection, "SELECT Tobis FROM matching_matrix ORDER BY sharc_kino_id"), ["1", "2, 3"]);
        assert_eq!(overview(&connection).unwrap().unresolved.len(), 2);

        // A refresh with only ambiguous candidates is still a valid replacement.
        connection.execute_batch("UPDATE tobis_Theater SET FFANr = '789' WHERE TheaterID = 4").unwrap();
        let summary = add_customer(&connection, &customer).unwrap();
        assert_eq!((summary.pairs, summary.unresolved), (0, 2));
    }

    #[test]
    fn adding_again_refreshes_and_each_customer_gets_a_column() {
        let connection = database();
        add_customer(&connection, &source("Tobis")).unwrap();
        connection
            .execute_batch("UPDATE tobis_Theater SET FFANr = '999' WHERE TheaterID = 3")
            .unwrap();

        add_customer(&connection, &source("tobis")).unwrap();
        add_customer(&connection, &source("Weltkino")).unwrap();

        assert_eq!(
            texts(
                &connection,
                "SELECT sharc_kino_id || ':' || \"tobis\" || ':' || \"Weltkino\" FROM matching_matrix"
            ),
            ["10:1:1", "20:2:2"]
        );
        remove_customer(&connection, "WELTKINO").unwrap();
        assert_eq!(
            overview(&connection)
                .unwrap()
                .customers
                .into_iter()
                .map(|summary| summary.customer)
                .collect::<Vec<_>>(),
            ["tobis"]
        );
    }

    #[test]
    fn a_filled_customer_pairs_by_its_own_and_its_filled_numbers() {
        let connection = database();
        fill::upgrade(&connection).unwrap();
        connection
            .execute_batch(
                "INSERT INTO matchduck_fill_runs (customer, source_table, ran_at, known, correct, wrong, undecided) \
                     VALUES ('Alpen', 'alpen_Theater', now()::TIMESTAMP, 0, 0, 0, 0); \
                 INSERT INTO matchduck_fill (customer, theater_id, current_ffa, status, proposed_ffa, number_in_use, ran_at) \
                     VALUES ('Alpen', '1', 123, 'hasNumber', NULL, false, now()::TIMESTAMP), \
                            ('Alpen', '2', NULL, 'auto', 456, false, now()::TIMESTAMP), \
                            ('Alpen', '3', NULL, 'review', NULL, false, now()::TIMESTAMP), \
                            ('Alpen', '4', NULL, 'none', NULL, false, now()::TIMESTAMP), \
                            ('Other', '9', 123, 'hasNumber', NULL, false, now()::TIMESTAMP); \
                 INSERT INTO matchduck_fill_decisions (customer, theater_id, kind, ffa_nr, decided_by, confirmed) \
                     VALUES ('Alpen', '3', 'accept', 789, 'assistant', false);",
            )
            .unwrap();
        let source = |customer: &str| FillSource {
            customer: customer.into(),
            sharc_table: "sharc_saal".into(),
            sharc_key: "Kino FFA ID".into(),
            sharc_id_column: "Kino ID".into(),
        };

        let summary = add_from_fill(&connection, &source("alpen")).unwrap();

        assert_eq!((summary.customer.as_str(), summary.pairs, summary.unresolved), ("Alpen", 2, 2));
        assert_eq!(summary.matched_by, "fill of Alpen = sharc_saal.Kino FFA ID");
        assert_eq!(
            texts(&connection, "SELECT sharc_kino_id || '=' || \"Alpen\" FROM matching_matrix"),
            ["10=1", "20=2"]
        );
        assert_eq!(
            texts(&connection, "SELECT sharc_kino_id || ' ' || customer_theater_id FROM matchduck_unresolved ORDER BY 1"),
            ["30 3", "40 3"]
        );
        let error = add_from_fill(&connection, &source("Tobis")).err().unwrap();
        assert!(error.to_string().contains("There is no fill run for Tobis"));
    }
}

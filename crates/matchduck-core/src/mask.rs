//! Hides FFA numbers from the assistant. With the setting on, nothing the MCP tools return
//! holds an FFA number: each one is replaced by a token, the same token for the same number
//! everywhere, so the assistant can still compare, join, and group. The tokens come from a key
//! in the data folder, so they stay the same across sessions and nobody without the key can
//! compute them.
//!
//! Two things are masked: what the tools return ([`Masker::value`], [`Masker::text`]), and the
//! database that the `query` tool reads ([`build_copy`]): a copy in which the FFA columns
//! hold tokens. `query` opens only that copy, read-only and without file access, so no
//! statement reaches a number.
//!
//! What goes into the app stays as it is: tokens in the assistant's notes and arguments are
//! turned back into numbers before they are saved.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use duckdb::{AccessMode, Config, Connection};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::catalog::quote_identifier;
use crate::error::{Error, Result};
use crate::matching::quote_literal;
use crate::reference::{insert_rows, literal};

/// The name of the copy while it is attached to the real database.
const COPY: &str = "matchduck_claude_copy";
/// The texts of the copy before and after masking, while it is built.
const TEXTS: &str = "matchduck_mask_texts";
/// The hex digits of a token: 40 bits, so two of a few thousand numbers practically never collide.
const HASH_LENGTH: usize = 10;

/// Columns of matchduck's own tables that hold a source's cinema ID, with the column of the
/// row's number. A source such as an open-air list uses the number itself as the ID.
const ID_COLUMNS: [(&str, &str); 5] = [
    ("source_id", "ffa_nr"),
    ("id_a", "ffa_a"),
    ("id_b", "ffa_b"),
    ("ref_id", "ffa_nr"),
    ("reference_id", "reference_ffa"),
];

/// Columns of matchduck's own tables with sentences that name numbers.
const TEXT_COLUMNS: [&str; 4] = ["reason", "detail", "note", "assessment_note"];

/// Columns of imported tables that hold free text by their name, where someone may have typed
/// a number: they are masked like matchduck's sentences. Other text columns stay as they are,
/// because a figure in a name, a street, or an ID isn't an FFA number.
const NOTE_COLUMNS: [&str; 12] = [
    "notiz", "notizen", "bemerkung", "bemerkungen", "anmerkung", "kommentar", "hinweis", "info", "note", "notes",
    "comment", "remark",
];

/// The fields of a tool's answer with sentences that may name numbers.
const TEXT_KEYS: [&str; 7] = ["reason", "detail", "note", "text", "topic", "problem", "relation"];

/// The fields of a tool's answer that name a reference row or a difference by its key.
const KEY_KEYS: [&str; 2] = ["key", "right"];

pub struct Masker {
    key: String,
    /// Columns that hold FFA numbers without `ffa` in their name, as lowercase (table, column).
    columns: HashSet<(String, String)>,
}

impl Masker {
    /// `columns` are the FFA columns that the user chose for a source or a customer.
    pub fn new(key: &str, columns: impl IntoIterator<Item = (String, String)>) -> Masker {
        Masker {
            key: key.trim().to_owned(),
            columns: columns
                .into_iter()
                .map(|(table, column)| (table.to_lowercase(), column.to_lowercase()))
                .collect(),
        }
    }

    /// Changes when the masking would give another result.
    pub fn fingerprint(&self) -> String {
        let mut columns: Vec<String> = self.columns.iter().map(|(table, column)| format!("{table}.{column}")).collect();
        columns.sort();
        self.hash(&columns.join("|"))
    }

    fn hash(&self, text: &str) -> String {
        let digest = Sha256::digest(format!("{}:{text}", self.key).as_bytes());
        let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        hex[..HASH_LENGTH].to_owned()
    }

    /// The token of one value of an FFA column; [`Masker::token_sql`] gives the same in SQL.
    /// `0`, an empty text, and `-` mean no number and stay. A number gets `R-` with 4 digits
    /// (a regular cinema), `O-` with 7 (open air), and `U` with its length otherwise; one with 6
    /// digits is a hall, the cinema's token with the hall behind it. Anything else gets `X-`.
    pub fn token(&self, raw: &str) -> String {
        let mut value = raw.trim_matches(' ');
        if let Some((whole, zeros)) = value.split_once('.') {
            if !zeros.is_empty() && zeros.bytes().all(|byte| byte == b'0') && !zeros.contains('.') {
                value = whole;
            }
        }
        if ["", "0", "-"].contains(&value) {
            return value.to_owned();
        }
        if !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return format!("X-{}", self.hash(value));
        }
        let digits = value.trim_start_matches('0');
        match digits.len() {
            0 => "0".to_owned(),
            6 => format!("R-{}/{}", self.hash(&digits[..4]), &digits[4..]),
            4 => format!("R-{}", self.hash(digits)),
            7 => format!("O-{}", self.hash(digits)),
            length => format!("U{length}-{}", self.hash(digits)),
        }
    }

    pub fn number(&self, number: u32) -> String {
        self.token(&number.to_string())
    }

    /// [`Masker::token`] as a SQL expression over `expression`; NULL stays NULL.
    pub fn token_sql(&self, expression: &str) -> String {
        let value = format!("regexp_replace(trim(CAST({expression} AS VARCHAR), ' '), '\\.0+$', '')");
        let digits = format!("ltrim({value}, '0')");
        let hash = |text: &str| {
            format!("substr(sha256({} || {text}), 1, {HASH_LENGTH})", quote_literal(&format!("{}:", self.key)))
        };
        format!(
            "CASE WHEN {expression} IS NULL THEN NULL \
                  WHEN {value} IN ('', '0', '-') THEN {value} \
                  WHEN NOT regexp_full_match({value}, '[0-9]+') THEN 'X-' || {} \
                  ELSE CASE length({digits}) \
                      WHEN 0 THEN '0' \
                      WHEN 6 THEN 'R-' || {} || '/' || substr({digits}, 5, 2) \
                      WHEN 4 THEN 'R-' || {} \
                      WHEN 7 THEN 'O-' || {} \
                      ELSE 'U' || length({digits}) || '-' || {} END END",
            hash(&value),
            hash(&format!("substr({digits}, 1, 4)")),
            hash(&digits),
            hash(&digits),
            hash(&digits),
        )
    }

    pub fn is_ffa_column(&self, table: &str, column: &str) -> bool {
        let column = column.to_lowercase();
        column.contains("ffa") || self.columns.contains(&(table.to_lowercase(), column))
    }

    /// A text with every figure that could be an FFA number replaced by its token: one that
    /// matchduck's own sentences name as a number (`SHARC has 1185 for …`, `hall 01 of cinema
    /// 1185`, `has "118 5" as the FFA number`), and any other figure of 4, 6, or 7 digits. A
    /// figure that is named as an ID, is part of a date or of a word, or is a postal code stays.
    /// So a year or a house number of 4 digits becomes a token as well: better one token too
    /// many than a number that gets out.
    pub fn text(&self, text: &str) -> String {
        let text = self.quoted_values(text);
        let bytes = text.as_bytes();
        let mut masked = String::with_capacity(text.len());
        let mut index = 0;
        while index < bytes.len() {
            if !bytes[index].is_ascii_digit() {
                let next = text[index..].chars().next().map_or(1, char::len_utf8);
                masked.push_str(&text[index..index + next]);
                index += next;
                continue;
            }
            let end = index + bytes[index..].iter().take_while(|byte| byte.is_ascii_digit()).count();
            let (before, run, after) = (&text[..index], &text[index..end], &text[end..]);
            if is_number_in(before, run, after) {
                masked.push_str(&self.token(run));
            } else {
                masked.push_str(run);
            }
            index = end;
        }
        masked
    }

    /// `has "…" as the FFA number`, for a value that isn't a number.
    fn quoted_values(&self, text: &str) -> String {
        const OPEN: &str = "has \"";
        const CLOSE: &str = "\" as the FFA number";
        let mut masked = String::new();
        let mut rest = text;
        while let Some(start) = rest.find(OPEN) {
            let inner = &rest[start + OPEN.len()..];
            let Some(length) = inner.find(CLOSE) else { break };
            masked.push_str(&rest[..start + OPEN.len()]);
            masked.push_str(&self.token(&inner[..length]));
            rest = &inner[length..];
        }
        masked.push_str(rest);
        masked
    }

    /// The key of a reference row (`source/id/number`) or of a difference
    /// (`kind:row|row`), with tokens for the numbers.
    pub fn key(&self, key: &str) -> String {
        let (kind, rows) = match key.split_once(':') {
            Some((kind, rows)) => (Some(kind), rows),
            None => (None, key),
        };
        let rows: Vec<String> = rows
            .split('|')
            .map(|row| {
                let (Some(first), Some(last)) = (row.find('/'), row.rfind('/')) else {
                    return row.to_owned();
                };
                if first == last {
                    return row.to_owned();
                }
                let (source, id, number) = (&row[..first], &row[first + 1..last], &row[last + 1..]);
                let token = self.token(number);
                let id = if id == number { token.as_str() } else { id };
                format!("{source}/{id}/{token}")
            })
            .collect();
        match kind {
            Some(kind) => format!("{kind}:{}", rows.join("|")),
            None => rows.join("|"),
        }
    }

    /// A tool's answer with tokens for the numbers: every field with `ffa` in its name, the
    /// fields of a source row whose column holds numbers, an `id` that is the row's own number,
    /// keys of reference rows, and the figures in sentences.
    pub fn value(&self, value: Value) -> Value {
        match value {
            Value::Array(items) => Value::Array(items.into_iter().map(|item| self.value(item)).collect()),
            Value::Object(mut fields) => {
                if let (Some(Value::String(table)), Some(Value::Array(_))) = (fields.get("table"), fields.get("fields")) {
                    let table = table.clone();
                    if let Some(Value::Array(columns)) = fields.remove("fields") {
                        let columns = columns.into_iter().map(|field| self.source_field(&table, field)).collect();
                        fields.insert("fields".to_owned(), Value::Array(columns));
                    }
                }
                let own = ["ffa", "ffaNr"].iter().find_map(|key| fields.get(*key)).and_then(raw);
                Value::Object(
                    fields
                        .into_iter()
                        .map(|(key, field)| {
                            let masked = if key.to_lowercase().contains("ffa") {
                                self.number_field(field)
                            } else if key == "id" && own.is_some() && raw(&field) == own {
                                self.number_field(field)
                            } else {
                                match field {
                                    Value::String(text) if TEXT_KEYS.contains(&key.as_str()) => Value::String(self.text(&text)),
                                    Value::String(text) if KEY_KEYS.contains(&key.as_str()) => Value::String(self.key(&text)),
                                    other => self.value(other),
                                }
                            };
                            (key, masked)
                        })
                        .collect(),
                )
            }
            other => other,
        }
    }

    fn number_field(&self, field: Value) -> Value {
        match raw(&field) {
            Some(text) => Value::String(self.token(&text)),
            None => self.value(field),
        }
    }

    /// One `{ column, value }` of a source row.
    fn source_field(&self, table: &str, field: Value) -> Value {
        let Value::Object(mut field) = field else { return self.value(field) };
        let is_number = matches!(field.get("column"), Some(Value::String(column)) if self.is_ffa_column(table, column));
        if let Some(value) = field.remove("value") {
            let masked = match value {
                value if is_number => self.number_field(value),
                Value::String(text) => Value::String(self.text(&text)),
                other => other,
            };
            field.insert("value".to_owned(), masked);
        }
        Value::Object(field)
    }

    /// `text` with the tokens of `known` values turned back into the values, for what the
    /// assistant writes into the app. Tokens of other values stay.
    pub fn unmask_text(&self, text: &str, known: &[String]) -> String {
        let mut tokens: Vec<(String, &str)> = known
            .iter()
            .map(|value| (self.token(value), value.trim()))
            .filter(|(token, value)| token != value)
            .collect();
        // `R-…/01` before `R-…`.
        tokens.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
        tokens.dedup_by(|a, b| a.0 == b.0);
        let mut unmasked = text.to_owned();
        for (token, value) in tokens {
            if unmasked.contains(&token) {
                unmasked = unmasked.replace(&token, value);
            }
        }
        unmasked
    }
}

/// True when a text may hold a token, so [`Masker::unmask_text`] is worth its lookup.
pub fn may_hold_token(text: &str) -> bool {
    ["R-", "O-", "X-"].iter().any(|prefix| text.contains(prefix))
        || text.match_indices('U').any(|(index, _)| {
            let rest = text[index + 1..].trim_start_matches(|character: char| character.is_ascii_digit());
            rest.starts_with('-')
        })
}

/// The text of a number or a string; None for anything else.
fn raw(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => Some(number.to_string()),
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

/// Decides one figure of a text, by what stands around it.
fn is_number_in(before: &str, run: &str, after: &str) -> bool {
    let word_behind = after.chars().next().is_some_and(char::is_alphanumeric);
    if !word_behind && follows_ffa(before) {
        return true;
    }
    if word_behind || before.chars().next_back().is_some_and(char::is_alphanumeric) {
        return false;
    }
    if (before.ends_with("has ") || before.ends_with("cinema ")) && !after.starts_with(" digits") {
        return true;
    }
    if ![4, 6, 7].contains(&run.len()) {
        return false;
    }
    let digit = |character: Option<char>| character.is_some_and(|character| character.is_ascii_digit());
    let mut behind = after.chars();
    let mut ahead = before.chars().rev();
    let in_date = matches!(behind.next(), Some('-' | '.')) && digit(behind.next())
        || matches!(ahead.next(), Some('-' | '.')) && digit(ahead.next());
    !in_date && !names_an_id(before)
}

/// `FFA 1185`, `ffa1185`, `FFA-Nr.: 1185`.
fn follows_ffa(before: &str) -> bool {
    let before = before.to_lowercase();
    let before = before.trim_end_matches([' ', ':', '.', '#', '-']);
    let before = before.strip_suffix("nr").or(before.strip_suffix("nummer")).unwrap_or(before);
    before.trim_end_matches([' ', '-', '.']).ends_with("ffa")
}

/// `ID 4083`, `theater 4083`, `theaters 4083, 4084`.
fn names_an_id(before: &str) -> bool {
    let mut before = before;
    while let Some(list) = before.strip_suffix(", ") {
        let item = list.trim_end_matches(|character: char| character.is_ascii_digit());
        if item.len() == list.len() {
            break;
        }
        before = item;
    }
    let before = before.to_lowercase();
    ["id ", "theater ", "theaters "].iter().any(|word| before.ends_with(word))
}

/// The tables and views of the open database with their columns, in their order.
fn relations(connection: &Connection) -> Result<Vec<(String, Vec<(String, String)>)>> {
    let mut statement = connection.prepare(
        "SELECT c.table_name, c.column_name, c.data_type FROM duckdb_columns() AS c \
         WHERE c.database_name = current_database() AND c.schema_name = 'main' AND NOT c.internal \
         ORDER BY c.table_name, c.column_index",
    )?;
    let columns = statement.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?)))?;
    let mut relations: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for column in columns {
        let (table, column, data_type) = column?;
        match relations.last_mut() {
            Some((name, columns)) if *name == table => columns.push((column, data_type)),
            _ => relations.push((table, vec![(column, data_type)])),
        }
    }
    Ok(relations)
}

/// Every value of every FFA column of the open database, as text: what a token can stand for.
pub fn known_values(connection: &Connection, masker: &Masker) -> Result<Vec<String>> {
    let mut known = HashSet::new();
    for (table, columns) in relations(connection)? {
        for (column, _) in columns.iter().filter(|(column, _)| masker.is_ffa_column(&table, column)) {
            let column = quote_identifier(column);
            let mut statement = connection.prepare(&format!(
                "SELECT DISTINCT regexp_replace(trim(CAST({column} AS VARCHAR), ' '), '\\.0+$', '') FROM {} \
                 WHERE {column} IS NOT NULL",
                quote_identifier(&table)
            ))?;
            for value in statement.query_map([], |row| row.get::<_, String>(0))? {
                known.insert(value?);
            }
        }
    }
    Ok(known.into_iter().collect())
}

/// Writes a copy of the open database to `target`, with tokens in the FFA columns, in the ID
/// columns that hold a number, and in matchduck's sentences. Views become tables. A number
/// never enters the copy: the texts are masked before they are copied.
pub fn build_copy(connection: &Connection, target: &Path, masker: &Masker) -> Result<()> {
    for path in [target.to_path_buf(), target.with_extension("duckdb.wal")] {
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(Error::io(format!("removing {}", path.display()))(error));
            }
            _ => {}
        }
    }
    let relations = relations(connection)?;
    let own = |table: &str| table.to_lowercase().starts_with("matchduck_");
    let is_text = |table: &str, column: &str, data_type: &str| {
        let column = column.to_lowercase();
        let names = if own(table) { &TEXT_COLUMNS[..] } else { &NOTE_COLUMNS[..] };
        data_type == "VARCHAR" && names.contains(&column.as_str())
    };

    let mut texts: HashMap<String, String> = HashMap::new();
    for (table, columns) in &relations {
        for (column, _) in columns.iter().filter(|(column, data_type)| is_text(table, column, data_type)) {
            let column = quote_identifier(column);
            let mut statement = connection.prepare(&format!(
                "SELECT DISTINCT {column} FROM {} WHERE {column} IS NOT NULL",
                quote_identifier(table)
            ))?;
            for text in statement.query_map([], |row| row.get::<_, String>(0))? {
                let text = text?;
                let masked = masker.text(&text);
                texts.insert(text, masked);
            }
        }
    }

    connection.execute_batch(&format!(
        "ATTACH {} AS {COPY} (READ_WRITE); \
         CREATE OR REPLACE TEMP TABLE {TEXTS} (original VARCHAR, masked VARCHAR);",
        quote_literal(&target.to_string_lossy())
    ))?;
    let built: Result<()> = (|| {
        insert_rows(
            connection,
            TEXTS,
            texts.iter().map(|(original, masked)| vec![literal(Some(original)), literal(Some(masked))]),
        )?;
        for (table, columns) in &relations {
            let has = |name: &str| columns.iter().any(|(column, _)| column.eq_ignore_ascii_case(name));
            let mut replaced = Vec::new();
            for (column, data_type) in columns {
                let quoted = quote_identifier(column);
                let lower = column.to_lowercase();
                let id_of = ID_COLUMNS.iter().find(|(id, number)| own(table) && *id == lower && has(number));
                let expression = if masker.is_ffa_column(table, column) {
                    masker.token_sql(&quoted)
                } else if let Some((_, number)) = id_of {
                    let number = quote_identifier(number);
                    format!(
                        "CASE WHEN CAST({quoted} AS VARCHAR) = CAST({number} AS VARCHAR) THEN {} \
                              ELSE CAST({quoted} AS VARCHAR) END",
                        masker.token_sql(&number)
                    )
                } else if is_text(table, column, data_type) {
                    format!("(SELECT any_value(m.masked) FROM {TEXTS} AS m WHERE m.original = {quoted})")
                } else {
                    continue;
                };
                replaced.push(format!("{expression} AS {quoted}"));
            }
            let select = if replaced.is_empty() {
                "*".to_owned()
            } else {
                format!("* REPLACE ({})", replaced.join(", "))
            };
            let name = quote_identifier(table);
            connection.execute_batch(&format!("CREATE TABLE {COPY}.main.{name} AS SELECT {select} FROM main.{name}"))?;
        }
        Ok(())
    })();
    let closed = connection.execute_batch(&format!("DROP TABLE IF EXISTS {TEXTS}; DETACH {COPY};"));
    built?;
    Ok(closed?)
}

/// Opens the copy the way the `query` tool reads it: read-only, and without access to any
/// file, so no statement can attach or read the real database. DuckDB doesn't let a statement
/// turn file access back on.
pub fn open_copy(path: &Path) -> Result<Connection> {
    let config = Config::default()
        .access_mode(AccessMode::ReadOnly)?
        .enable_external_access(false)?;
    Connection::open_with_flags(path, config).map_err(|source| Error::OpenDatabase {
        path: path.to_path_buf(),
        source,
    })
}

/// How two numbers resemble each other, when that points to a typo: with the numbers hidden,
/// the assistant can't see it. None when they don't, or are the same.
pub fn resemblance(own: u32, other: u32) -> Option<&'static str> {
    let (own, other) = (own.to_string(), other.to_string());
    if own == other {
        return None;
    }
    let (short, long) = if own.len() <= other.len() { (&own, &other) } else { (&other, &own) };
    let one_apart = match long.len() - short.len() {
        0 => short.bytes().zip(long.bytes()).filter(|(a, b)| a != b).count() == 1,
        1 => (0..long.len()).any(|skip| {
            long.bytes().enumerate().filter(|(index, _)| *index != skip).map(|(_, byte)| byte).eq(short.bytes())
        }),
        _ => false,
    };
    if one_apart {
        Some("one digit apart")
    } else if short.len() >= 3 && long.ends_with(short.as_str()) {
        Some("the longer number ends with the shorter one")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn masker() -> Masker {
        Masker::new("key", [("liste".to_owned(), "Nummer".to_owned())])
    }

    fn texts(connection: &Connection, sql: &str) -> Vec<String> {
        let mut statement = connection.prepare(sql).unwrap();
        statement
            .query_map([], |row| row.get::<_, Option<String>>(0))
            .unwrap()
            .map(|text| text.unwrap().unwrap_or("NULL".into()))
            .collect()
    }

    #[test]
    fn a_token_says_the_kind_of_number_and_nothing_of_its_digits() {
        let masker = masker();
        let cinema = masker.token("1185");
        assert!(cinema.starts_with("R-") && cinema.len() == 12 && !cinema.contains("1185"));
        assert_eq!(masker.number(1185), cinema);
        assert_eq!(masker.token(" 1185 "), cinema);
        assert_eq!(masker.token("01185"), cinema);
        assert_eq!(masker.token("1185.0"), cinema);
        assert_eq!(masker.token("118501"), format!("{cinema}/01"));
        assert!(masker.token("1001920").starts_with("O-"));
        assert!(masker.token("419").starts_with("U3-"));
        assert!(masker.token("11597").starts_with("U5-"));
        assert!(masker.token("2271 01").starts_with("X-"));
        for none in ["", "0", "-", "000"] {
            assert_eq!(masker.token(none), if none == "000" { "0" } else { none });
        }
        assert_ne!(masker.token("1185"), masker.token("1184"));
        assert_ne!(Masker::new("other", []).token("1185"), cinema);
    }

    #[test]
    fn sql_gives_the_same_tokens() {
        let masker = masker();
        let connection = Connection::open_in_memory().unwrap();
        let values = ["1185", " 1185 ", "01185", "1185.0", "118501", "1001920", "419", "11597", "2271 01", "", "0", "-", "000"];
        for value in values {
            let from_sql: String = connection
                .query_row(&format!("SELECT {}", masker.token_sql(&quote_literal(value))), [], |row| row.get(0))
                .unwrap_or_else(|error| panic!("{value}: {error}"));
            assert_eq!(from_sql, masker.token(value), "{value}");
        }
        let null: Option<String> = connection
            .query_row(&format!("SELECT {}", masker.token_sql("CAST(NULL AS INTEGER)")), [], |row| row.get(0))
            .unwrap();
        assert_eq!(null, None);
        let integer: String = connection.query_row(&format!("SELECT {}", masker.token_sql("1185")), [], |row| row.get(0)).unwrap();
        assert_eq!(integer, masker.token("1185"));
        let double: String = connection
            .query_row(&format!("SELECT {}", masker.token_sql("CAST(1185 AS DOUBLE)")), [], |row| row.get(0))
            .unwrap();
        assert_eq!(double, masker.token("1185"));
    }

    #[test]
    fn a_text_loses_its_numbers_and_keeps_ids_dates_and_postal_codes() {
        let masker = masker();
        let (a, b) = (masker.token("1185"), masker.token("1184"));
        assert_eq!(
            masker.text("SHARC has 1185 for Welttheater, Backofenstr. 5, 37574 Einbeck, which looks like the same cinema; the customer has 1184."),
            format!("SHARC has {a} for Welttheater, Backofenstr. 5, 37574 Einbeck, which looks like the same cinema; the customer has {b}.")
        );
        assert_eq!(
            masker.text("FILMAGENTIN has 1185 for Loe Studios, Hülsstraße 23, 45772 Marl, but theaters 4083, 4084 already have it."),
            format!("FILMAGENTIN has {a} for Loe Studios, Hülsstraße 23, 45772 Marl, but theaters 4083, 4084 already have it.")
        );
        assert_eq!(
            masker.text("A has 419 for Apollo. An FFA number has 4 digits, or 7 for an open-air venue; hall 01 of cinema 1185."),
            format!("A has {} for Apollo. An FFA number has 4 digits, or 7 for an open-air venue; hall 01 of cinema {a}.", masker.token("419"))
        );
        assert_eq!(
            masker.text("OPENAIR has \"100 30 44\" as the FFA number of Filmnächte, 83301 Traunreut."),
            format!("OPENAIR has \"{}\" as the FFA number of Filmnächte, 83301 Traunreut.", masker.token("100 30 44"))
        );
        assert_eq!(
            masker.text("TheaterID 1443 closed on 2024-05-01 (01.05.2024) with 1185, hall 118501, open air 1001920; Kino ID 511."),
            format!(
                "TheaterID 1443 closed on 2024-05-01 (01.05.2024) with {a}, hall {a}/01, open air {}; Kino ID 511.",
                masker.token("1001920")
            )
        );
        assert_eq!(
            masker.text("ffa1185?/1184, FFA-Nr.: 419, FFA 11597"),
            format!("ffa{a}?/{b}, FFA-Nr.: {}, FFA {}", masker.token("419"), masker.token("11597"))
        );
        // A token stays as it is, whatever digits its hash has.
        let once = masker.text("1185 and 118501 and 1001920 and 419 has 419");
        assert_eq!(masker.text(&once), once);
    }

    #[test]
    fn tokens_in_a_text_turn_back_into_known_values() {
        let masker = masker();
        let known = vec!["1185".to_owned(), "118501".to_owned(), "0".to_owned(), "1001920".to_owned()];
        let text = format!(
            "{} is the Deli, hall {}; {} is its open air; {} is unknown.",
            masker.token("1185"),
            masker.token("118501"),
            masker.token("1001920"),
            masker.token("7777")
        );
        assert!(may_hold_token(&text) && !may_hold_token("Same name and address."));
        assert_eq!(
            masker.unmask_text(&text, &known),
            format!("1185 is the Deli, hall 118501; 1001920 is its open air; {} is unknown.", masker.token("7777"))
        );
    }

    #[test]
    fn an_answer_loses_its_numbers_field_by_field() {
        let masker = masker();
        let token = |number: &str| json!(masker.token(number));
        let answer = json!({
            "theaterId": "1185",
            "currentFfa": 1184,
            "proposedFfa": null,
            "numberHolders": ["1185"],
            "reason": "SHARC has 1185 for Deli.",
            "candidates": [
                { "ffaNr": 1185, "id": "511", "source": "SHARC", "postalCode": "37574" },
                { "ffaNr": 1001920, "id": "1001920", "source": "OPENAIR" }
            ],
            "issue": { "key": "number_disputed:openair/1001920/1001920|sharc/511/1185", "a": { "id": "511", "ffa": "1185" } },
            "assessment": { "right": "sharc/511/1185", "note": "TOBIS has 1185 too." },
            "rows": [[
                { "table": "sharc_saal", "fields": [{ "column": "Kino ID", "value": 1185 }, { "column": "FFA ID", "value": 118501 }, { "column": "Notiz", "value": "neu: 1185" }] },
                { "table": "liste", "fields": [{ "column": "Nummer", "value": "1185" }] }
            ]]
        });
        assert_eq!(
            masker.value(answer),
            json!({
                "theaterId": "1185",
                "currentFfa": token("1184"),
                "proposedFfa": null,
                "numberHolders": ["1185"],
                "reason": format!("SHARC has {} for Deli.", masker.token("1185")),
                "candidates": [
                    { "ffaNr": token("1185"), "id": "511", "source": "SHARC", "postalCode": "37574" },
                    { "ffaNr": token("1001920"), "id": token("1001920"), "source": "OPENAIR" }
                ],
                "issue": {
                    "key": format!(
                        "number_disputed:openair/{0}/{0}|sharc/511/{1}",
                        masker.token("1001920"),
                        masker.token("1185")
                    ),
                    "a": { "id": "511", "ffa": token("1185") }
                },
                "assessment": {
                    "right": format!("sharc/511/{}", masker.token("1185")),
                    "note": format!("TOBIS has {} too.", masker.token("1185"))
                },
                "rows": [[
                    { "table": "sharc_saal", "fields": [
                        { "column": "Kino ID", "value": 1185 },
                        { "column": "FFA ID", "value": token("118501") },
                        { "column": "Notiz", "value": format!("neu: {}", masker.token("1185")) }
                    ] },
                    { "table": "liste", "fields": [{ "column": "Nummer", "value": token("1185") }] }
                ]]
            })
        );
    }

    #[test]
    fn numbers_resemble_each_other_when_a_typo_explains_the_difference() {
        assert_eq!(resemblance(419, 4196), Some("one digit apart"));
        assert_eq!(resemblance(1971, 1972), Some("one digit apart"));
        assert_eq!(resemblance(1920, 1001920), Some("the longer number ends with the shorter one"));
        assert_eq!(resemblance(1185, 1185), None);
        assert_eq!(resemblance(3435, 2968), None);
    }

    #[test]
    fn the_copy_holds_tokens_and_its_connection_reaches_nothing_else() {
        let dir = std::env::temp_dir().join(format!("matchduck-mask-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let (real, copy) = (dir.join("real.duckdb"), dir.join("copy.duckdb"));
        let masker = masker();
        {
            let connection = Connection::open(&real).unwrap();
            connection
                .execute_batch(
                    "CREATE TABLE kunde_Theater (TheaterID INTEGER, Theater VARCHAR, FFANr INTEGER, Notiz VARCHAR); \
                     INSERT INTO kunde_Theater VALUES (1185, 'Deli 1185', 1185, 'alt: ffa1184'), (2, 'Neu', 0, NULL), (3, 'Saal', 118501, NULL), \
                         (4, 'Ohne', NULL, NULL); \
                     CREATE TABLE liste (Nummer VARCHAR, Name VARCHAR); \
                     INSERT INTO liste VALUES ('1001920', 'Open Air'), ('-', 'Ohne'); \
                     CREATE TABLE matchduck_reference (source VARCHAR, source_id VARCHAR, ffa_nr INTEGER, name VARCHAR); \
                     INSERT INTO matchduck_reference VALUES ('SHARC', '511', 1185, 'Deli'), ('OPENAIR', '1001920', 1001920, 'Open Air'); \
                     CREATE TABLE matchduck_fill (theater_id VARCHAR, current_ffa INTEGER, reason VARCHAR); \
                     INSERT INTO matchduck_fill VALUES ('2', NULL, 'SHARC has 1185 for Deli, but theater 1185 already has it.'), \
                         ('4', NULL, NULL); \
                     CREATE VIEW matchduck_fill_conflicts AS SELECT theater_id, reason FROM matchduck_fill WHERE reason IS NOT NULL;",
                )
                .unwrap();
        }
        let connection = Connection::open_with_flags(&real, Config::default().access_mode(AccessMode::ReadOnly).unwrap()).unwrap();
        build_copy(&connection, &copy, &masker).unwrap();
        // Building again replaces the copy.
        build_copy(&connection, &copy, &masker).unwrap();
        let mut known = known_values(&connection, &masker).unwrap();
        known.sort();
        assert_eq!(known, ["-", "0", "1001920", "1185", "118501"]);
        drop(connection);

        let masked = open_copy(&copy).unwrap();
        let (deli, open_air) = (masker.token("1185"), masker.token("1001920"));
        assert_eq!(
            texts(&masked, "SELECT TheaterID || ' ' || coalesce(FFANr, 'NULL') FROM kunde_Theater ORDER BY TheaterID"),
            ["2 0".to_owned(), "3 ".to_owned() + &deli + "/01", "4 NULL".to_owned(), format!("1185 {deli}")]
        );
        assert_eq!(texts(&masked, "SELECT Nummer FROM liste ORDER BY Name"), ["-".to_owned(), open_air.clone()]);
        // A note column loses its numbers; a name keeps its figures.
        assert_eq!(
            texts(&masked, "SELECT Theater || ' | ' || Notiz FROM kunde_Theater WHERE TheaterID = 1185"),
            [format!("Deli 1185 | alt: ffa{}", masker.token("1184"))]
        );
        assert_eq!(
            texts(&masked, "SELECT source_id || ' ' || ffa_nr FROM matchduck_reference ORDER BY source"),
            [format!("{open_air} {open_air}"), format!("511 {deli}")]
        );
        let reason = format!("SHARC has {deli} for Deli, but theater 1185 already has it.");
        assert_eq!(texts(&masked, "SELECT reason FROM matchduck_fill ORDER BY theater_id"), [reason.clone(), "NULL".to_owned()]);
        assert_eq!(texts(&masked, "SELECT reason FROM matchduck_fill_conflicts"), [reason]);
        // A join on the number still works, on the tokens.
        assert_eq!(
            texts(&masked, "SELECT r.name FROM kunde_Theater AS t JOIN matchduck_reference AS r ON r.ffa_nr = t.FFANr"),
            ["Deli"]
        );

        let refused = |sql: String| masked.execute_batch(&sql).unwrap_err().to_string();
        let real = real.to_string_lossy();
        for sql in [
            format!("ATTACH '{real}' AS r (READ_ONLY)"),
            format!("SELECT * FROM '{real}'"),
            format!("SELECT * FROM read_text('{real}')"),
            format!("COPY kunde_Theater TO '{}/out.csv'", dir.display()),
        ] {
            assert!(refused(sql.clone()).contains("disabled by configuration"), "{sql}");
        }
        assert!(refused("SET enable_external_access = true".into()).contains("Cannot enable external access"));
        assert!(refused("DELETE FROM kunde_Theater".into()).contains("read-only"));
        std::fs::remove_dir_all(&dir).ok();
    }
}

//! Reads T-SQL dump files, such as Beekeeper's export of an MSSQL table: `CREATE TABLE`
//! gives the columns and their types, `INSERT … VALUES` the rows, and every other
//! statement is skipped. Statements are split by a tokenizer that knows strings, since
//! values can hold `;` and line breaks and a statement can start on the line of the last.

use std::fmt;

use crate::file_import::Encoding;

/// One table of a dump, its columns typed for DuckDB.
#[derive(Debug)]
pub struct Table {
    /// The name in `CREATE TABLE`, without schema: `Theater` for `[dbo].[Theater]`.
    pub name: String,
    pub columns: Vec<Column>,
    /// One value per column, in the column order of `CREATE TABLE`.
    pub rows: Vec<Vec<Literal>>,
}

#[derive(Debug)]
pub struct Column {
    pub name: String,
    /// The DuckDB type, such as `INTEGER` or `DECIMAL(18,0)`.
    pub data_type: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Null,
    Text(String),
    /// As written, with its sign: `-12.50`.
    Number(String),
    Binary(Vec<u8>),
}

#[derive(Debug, PartialEq)]
pub enum DumpError {
    Syntax { line: usize, message: String },
    MissingCreate(String),
    NoTables,
}

impl fmt::Display for DumpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DumpError::Syntax { line, message } => write!(formatter, "line {line}: {message}"),
            DumpError::MissingCreate(table) => write!(
                formatter,
                "has rows for {table} but no CREATE TABLE for it; export the table with its structure"
            ),
            DumpError::NoTables => write!(
                formatter,
                "has no CREATE TABLE statement; export the table with its structure"
            ),
        }
    }
}

type Parsed<T> = std::result::Result<T, DumpError>;

fn syntax<T>(line: usize, message: impl Into<String>) -> Parsed<T> {
    Err(DumpError::Syntax {
        line,
        message: message.into(),
    })
}

/// Honours a UTF-8 or UTF-16 byte-order mark; otherwise UTF-8, and Windows-1252 when the
/// bytes aren't valid UTF-8 (reported as Latin-1, as for CSV files).
pub fn decode(bytes: &[u8]) -> Parsed<(String, Encoding)> {
    let utf16 = |body: &[u8], from: fn([u8; 2]) -> u16| {
        if body.len() % 2 != 0 {
            return syntax(1, "the file starts as UTF-16 but has an odd number of bytes");
        }
        let units: Vec<u16> = body
            .chunks_exact(2)
            .map(|pair| from([pair[0], pair[1]]))
            .collect();
        String::from_utf16(&units)
            .map(|text| (text, Encoding::Utf16))
            .or_else(|_| syntax(1, "the file starts as UTF-16 but isn't valid UTF-16"))
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => match std::str::from_utf8(rest) {
            Ok(text) => Ok((text.to_owned(), Encoding::Utf8)),
            Err(_) => syntax(1, "the file starts as UTF-8 but isn't valid UTF-8"),
        },
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => Ok((text.to_owned(), Encoding::Utf8)),
            Err(_) => Ok((bytes.iter().map(|&byte| windows_1252(byte)).collect(), Encoding::Latin1)),
        },
    }
}

fn windows_1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => HIGH[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

/// The tables of a dump in the order of their `CREATE TABLE`, each with its rows.
pub fn parse(text: &str) -> Parsed<Vec<Table>> {
    let mut parser = Parser {
        tokens: tokenize(text)?,
        position: 0,
    };
    let mut creates: Vec<(usize, Table)> = Vec::new();
    let mut inserts: Vec<Insert> = Vec::new();
    while let Some(token) = parser.peek() {
        if token.is_punct(';') {
            parser.position += 1;
        } else if token.is_word("CREATE") && parser.peek_at(1).is_some_and(|next| next.is_word("TABLE")) {
            let (line, table) = parser.create_table()?;
            if creates.iter().any(|(_, other)| other.name.eq_ignore_ascii_case(&table.name)) {
                return syntax(line, format!("a second CREATE TABLE for {}", table.name));
            }
            creates.push((line, table));
        } else if token.is_word("INSERT") {
            inserts.push(parser.insert()?);
        } else {
            parser.skip_statement();
        }
    }
    let mut tables: Vec<Table> = creates.into_iter().map(|(_, table)| table).collect();
    for insert in inserts {
        let table = tables
            .iter_mut()
            .find(|table| table.name.eq_ignore_ascii_case(&insert.table))
            .ok_or_else(|| DumpError::MissingCreate(insert.table.clone()))?;
        fill(table, insert)?;
    }
    if tables.is_empty() {
        return Err(DumpError::NoTables);
    }
    Ok(tables)
}

/// The DuckDB type for a T-SQL type and its arguments, such as `decimal` and `(10, 2)`.
/// Unknown types become `VARCHAR`. T-SQL `timestamp` is a row version, not a time.
pub fn duckdb_type(tsql: &str, arguments: &[String]) -> String {
    let number = |index: usize, default: u32| {
        arguments
            .get(index)
            .and_then(|argument| argument.parse::<u32>().ok())
            .unwrap_or(default)
    };
    match tsql.to_ascii_lowercase().as_str() {
        "int" | "integer" => "INTEGER".into(),
        "bigint" => "BIGINT".into(),
        "smallint" | "tinyint" => "SMALLINT".into(),
        "bit" => "BOOLEAN".into(),
        "datetime" | "datetime2" | "smalldatetime" => "TIMESTAMP".into(),
        "date" => "DATE".into(),
        "numeric" | "decimal" => {
            let precision = number(0, 18).clamp(1, 38);
            format!("DECIMAL({precision},{})", number(1, 0).min(precision))
        }
        "money" => "DECIMAL(19,4)".into(),
        "smallmoney" => "DECIMAL(10,4)".into(),
        "float" | "real" => "DOUBLE".into(),
        "timestamp" | "rowversion" | "binary" | "varbinary" | "image" => "BLOB".into(),
        _ => "VARCHAR".into(),
    }
}

struct Insert {
    table: String,
    /// The column list, or None for all columns in table order.
    columns: Option<Vec<(usize, String)>>,
    /// Each row with the line where it starts.
    rows: Vec<(usize, Vec<Literal>)>,
}

fn fill(table: &mut Table, insert: Insert) -> Parsed<()> {
    let indexes: Vec<usize> = match &insert.columns {
        None => (0..table.columns.len()).collect(),
        Some(columns) => {
            let mut indexes = Vec::new();
            for (line, name) in columns {
                let index = table
                    .columns
                    .iter()
                    .position(|column| column.name.eq_ignore_ascii_case(name))
                    .map_or_else(
                        || syntax(*line, format!("{} has no column {name}", table.name)),
                        Ok,
                    )?;
                if indexes.contains(&index) {
                    return syntax(*line, format!("the column {name} is listed twice"));
                }
                indexes.push(index);
            }
            indexes
        }
    };
    for (line, values) in insert.rows {
        if values.len() != indexes.len() {
            return syntax(
                line,
                format!(
                    "a row for {} has {} values for {} columns",
                    table.name,
                    values.len(),
                    indexes.len()
                ),
            );
        }
        let mut row = vec![Literal::Null; table.columns.len()];
        for (index, value) in indexes.iter().zip(values) {
            let column = &table.columns[*index];
            let binary_column = column.data_type == "BLOB";
            let mismatch = match &value {
                Literal::Binary(_) => !binary_column,
                Literal::Number(_) => binary_column,
                Literal::Null | Literal::Text(_) => false,
            };
            if mismatch {
                return syntax(
                    line,
                    format!(
                        "the column {} is {} in DuckDB, but its value is {}",
                        column.name,
                        column.data_type,
                        if binary_column { "a number" } else { "a hex literal" }
                    ),
                );
            }
            row[*index] = value;
        }
        table.rows.push(row);
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// A bare identifier or keyword.
    Word(String),
    /// An identifier in `[…]` or `"…"`.
    Quoted(String),
    Text(String),
    Hex(Vec<u8>),
    Number(String),
    Punct(char),
}

struct Spanned {
    token: Token,
    line: usize,
}

impl Spanned {
    fn is_word(&self, keyword: &str) -> bool {
        matches!(&self.token, Token::Word(word) if word.eq_ignore_ascii_case(keyword))
    }

    fn is_punct(&self, character: char) -> bool {
        self.token == Token::Punct(character)
    }

    fn describe(&self) -> String {
        match &self.token {
            Token::Word(word) | Token::Quoted(word) => word.clone(),
            Token::Text(text) => format!("'{text}'"),
            Token::Hex(_) => "a hex literal".into(),
            Token::Number(number) => number.clone(),
            Token::Punct(character) => character.to_string(),
        }
    }
}

fn tokenize(text: &str) -> Parsed<Vec<Spanned>> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    let mut line = 1;
    let at = |index: usize| chars.get(index).copied().unwrap_or('\0');
    while index < chars.len() {
        let character = chars[index];
        let start_line = line;
        let token = match character {
            '\n' => {
                line += 1;
                index += 1;
                continue;
            }
            _ if character.is_whitespace() => {
                index += 1;
                continue;
            }
            '-' if at(index + 1) == '-' => {
                while index < chars.len() && chars[index] != '\n' {
                    index += 1;
                }
                continue;
            }
            '/' if at(index + 1) == '*' => {
                index += 2;
                loop {
                    match chars.get(index) {
                        None => return syntax(start_line, "a /* comment isn't closed"),
                        Some('*') if at(index + 1) == '/' => break,
                        Some('\n') => line += 1,
                        Some(_) => {}
                    }
                    index += 1;
                }
                index += 2;
                continue;
            }
            '[' => Token::Quoted(quoted(&chars, &mut index, &mut line, ']')?),
            '"' => Token::Quoted(quoted(&chars, &mut index, &mut line, '"')?),
            '\'' => Token::Text(quoted(&chars, &mut index, &mut line, '\'')?),
            'N' | 'n' if at(index + 1) == '\'' => {
                index += 1;
                Token::Text(quoted(&chars, &mut index, &mut line, '\'')?)
            }
            'X' | 'x' if at(index + 1) == '\'' => {
                index += 1;
                let digits = quoted(&chars, &mut index, &mut line, '\'')?;
                Token::Hex(hex_bytes(&digits).map_or_else(|| syntax(start_line, "a hex literal holds a character that isn't a hex digit"), Ok)?)
            }
            '0' if matches!(at(index + 1), 'x' | 'X') => {
                index += 2;
                let start = index;
                while at(index).is_ascii_hexdigit() {
                    index += 1;
                }
                let digits: String = chars[start..index].iter().collect();
                Token::Hex(hex_bytes(&digits).unwrap_or_default())
            }
            _ if character.is_ascii_digit() || (character == '.' && at(index + 1).is_ascii_digit()) => {
                let start = index;
                while at(index).is_ascii_digit() || at(index) == '.' {
                    index += 1;
                }
                if matches!(at(index), 'e' | 'E')
                    && (at(index + 1).is_ascii_digit()
                        || (matches!(at(index + 1), '+' | '-') && at(index + 2).is_ascii_digit()))
                {
                    index += 2;
                    while at(index).is_ascii_digit() {
                        index += 1;
                    }
                }
                Token::Number(chars[start..index].iter().collect())
            }
            _ if character.is_alphabetic() || matches!(character, '_' | '@' | '#') => {
                let start = index;
                while at(index).is_alphanumeric() || matches!(at(index), '_' | '@' | '#' | '$') {
                    index += 1;
                }
                Token::Word(chars[start..index].iter().collect())
            }
            _ => {
                index += 1;
                Token::Punct(character)
            }
        };
        tokens.push(Spanned {
            token,
            line: start_line,
        });
    }
    Ok(tokens)
}

/// Reads from the opening character at `index` to the closing one, where a doubled
/// closing character stands for itself (`''`, `]]`, `""`), and leaves `index` behind it.
fn quoted(chars: &[char], index: &mut usize, line: &mut usize, close: char) -> Parsed<String> {
    let start_line = *line;
    let mut text = String::new();
    *index += 1;
    loop {
        match chars.get(*index) {
            None => {
                let what = if close == '\'' { "a string" } else { "a quoted name" };
                return syntax(start_line, format!("{what} isn't closed"));
            }
            Some(&character) if character == close => {
                if chars.get(*index + 1) == Some(&close) {
                    text.push(close);
                    *index += 2;
                } else {
                    *index += 1;
                    return Ok(text);
                }
            }
            Some(&character) => {
                if character == '\n' {
                    *line += 1;
                }
                text.push(character);
                *index += 1;
            }
        }
    }
}

/// An odd number of digits is read with a leading zero, as MSSQL does.
fn hex_bytes(digits: &str) -> Option<Vec<u8>> {
    let padded = if digits.len() % 2 == 1 {
        format!("0{digits}")
    } else {
        digits.to_owned()
    };
    (0..padded.len())
        .step_by(2)
        .map(|start| u8::from_str_radix(padded.get(start..start + 2)?, 16).ok())
        .collect()
}

struct Parser {
    tokens: Vec<Spanned>,
    position: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Spanned> {
        self.tokens.get(self.position)
    }

    fn peek_at(&self, offset: usize) -> Option<&Spanned> {
        self.tokens.get(self.position + offset)
    }

    fn last_line(&self) -> usize {
        self.tokens.last().map_or(1, |token| token.line)
    }

    fn next(&mut self, expected: &str) -> Parsed<&Spanned> {
        let line = self.last_line();
        let token = self.tokens.get(self.position).map_or_else(
            || syntax(line, format!("the file ends where {expected} should follow")),
            Ok,
        )?;
        self.position += 1;
        Ok(token)
    }

    fn expect_punct(&mut self, character: char, expected: &str) -> Parsed<usize> {
        let token = self.next(expected)?;
        if token.is_punct(character) {
            Ok(token.line)
        } else {
            syntax(token.line, format!("expected {expected}, found {}", token.describe()))
        }
    }

    fn identifier(&mut self, expected: &str) -> Parsed<(usize, String)> {
        let token = self.next(expected)?;
        match &token.token {
            Token::Word(name) | Token::Quoted(name) => Ok((token.line, name.clone())),
            _ => syntax(token.line, format!("expected {expected}, found {}", token.describe())),
        }
    }

    /// `[dbo].[Theater]`, `[dbo].Theater`, or `Theater`; returns the last part.
    fn table_name(&mut self) -> Parsed<(usize, String)> {
        let (line, mut name) = self.identifier("a table name")?;
        while self.peek().is_some_and(|token| token.is_punct('.')) {
            self.position += 1;
            name = self.identifier("a table name")?.1;
        }
        Ok((line, name))
    }

    /// Skips to the `;` that ends the statement, or to the next statement that's read.
    fn skip_statement(&mut self) {
        self.position += 1;
        let mut depth = 0usize;
        while let Some(token) = self.tokens.get(self.position) {
            if depth == 0
                && (token.is_word("INSERT")
                    || (token.is_word("CREATE")
                        && self.peek_at(1).is_some_and(|next| next.is_word("TABLE"))))
            {
                return;
            }
            self.position += 1;
            match token.token {
                Token::Punct('(') => depth += 1,
                Token::Punct(')') => depth = depth.saturating_sub(1),
                Token::Punct(';') if depth == 0 => return,
                _ => {}
            }
        }
    }

    /// Skips the rest of a column definition or constraint, up to the `,` or `)` after it.
    fn skip_element(&mut self, table: &str, line: usize) -> Parsed<()> {
        let mut depth = 0usize;
        loop {
            let Some(token) = self.tokens.get(self.position) else {
                return syntax(line, format!("the CREATE TABLE for {table} isn't closed"));
            };
            match token.token {
                Token::Punct(',' | ')') if depth == 0 => return Ok(()),
                Token::Punct('(') => depth += 1,
                Token::Punct(')') => depth -= 1,
                _ => {}
            }
            self.position += 1;
        }
    }

    fn create_table(&mut self) -> Parsed<(usize, Table)> {
        self.position += 2;
        let (line, name) = self.table_name()?;
        self.expect_punct('(', "( after the table name")?;
        let mut columns = Vec::new();
        loop {
            if self.peek().is_some_and(|token| token.is_punct(')')) {
                self.position += 1;
                break;
            }
            let is_constraint = self.peek().is_some_and(|token| {
                ["CONSTRAINT", "PRIMARY", "UNIQUE", "FOREIGN", "CHECK", "INDEX", "PERIOD"]
                    .iter()
                    .any(|keyword| token.is_word(keyword))
            });
            if !is_constraint {
                let (_, column) = self.identifier("a column name")?;
                // A computed column (`Total AS (a + b)`) has no values in the dump.
                if !self.peek().is_some_and(|token| token.is_word("AS")) {
                    let (_, tsql) = self.identifier(&format!("the type of {column}"))?;
                    let mut arguments = Vec::new();
                    if self.peek().is_some_and(|token| token.is_punct('(')) {
                        self.position += 1;
                        while let Some(token) = self.tokens.get(self.position) {
                            self.position += 1;
                            match &token.token {
                                Token::Punct(')') => break,
                                Token::Number(text) | Token::Word(text) => arguments.push(text.clone()),
                                _ => {}
                            }
                        }
                    }
                    columns.push(Column {
                        name: column,
                        data_type: duckdb_type(&tsql, &arguments),
                    });
                }
            }
            self.skip_element(&name, line)?;
            if self.next(") at the end of CREATE TABLE")?.is_punct(')') {
                break;
            }
        }
        Ok((
            line,
            Table {
                name,
                columns,
                rows: Vec::new(),
            },
        ))
    }

    fn insert(&mut self) -> Parsed<Insert> {
        self.position += 1;
        if self.peek().is_some_and(|token| token.is_word("INTO")) {
            self.position += 1;
        }
        let (line, table) = self.table_name()?;
        let mut columns = None;
        if self.peek().is_some_and(|token| token.is_punct('(')) {
            self.position += 1;
            let mut names = Vec::new();
            loop {
                names.push(self.identifier("a column name")?);
                if self.expect_punct_either(')', ',')? == ')' {
                    break;
                }
            }
            columns = Some(names);
        }
        let token = self.next("VALUES")?;
        if !token.is_word("VALUES") {
            return syntax(
                token.line.max(line),
                format!(
                    "expected VALUES, found {}; matchduck reads only INSERT … VALUES",
                    token.describe()
                ),
            );
        }
        let mut rows = Vec::new();
        loop {
            let row_line = self.expect_punct('(', "( before a row of values")?;
            let mut values = Vec::new();
            loop {
                values.push(self.value()?);
                if self.expect_punct_either(')', ',')? == ')' {
                    break;
                }
            }
            rows.push((row_line, values));
            if self.peek().is_some_and(|token| token.is_punct(',')) {
                self.position += 1;
            } else {
                break;
            }
        }
        Ok(Insert {
            table,
            columns,
            rows,
        })
    }

    fn expect_punct_either(&mut self, first: char, second: char) -> Parsed<char> {
        let token = self.next(&format!("{second} or {first}"))?;
        match token.token {
            Token::Punct(character) if character == first || character == second => Ok(character),
            _ => syntax(
                token.line,
                format!("expected {second} or {first}, found {}", token.describe()),
            ),
        }
    }

    fn value(&mut self) -> Parsed<Literal> {
        let token = self.next("a value")?;
        let line = token.line;
        let literal = match &token.token {
            Token::Text(text) => Literal::Text(text.clone()),
            Token::Number(number) => Literal::Number(number.clone()),
            Token::Hex(bytes) => Literal::Binary(bytes.clone()),
            Token::Word(word) if word.eq_ignore_ascii_case("NULL") => Literal::Null,
            Token::Punct(sign @ ('-' | '+')) => {
                let sign = *sign;
                match self.next("a number")?.token.clone() {
                    Token::Number(number) if sign == '-' => Literal::Number(format!("-{number}")),
                    Token::Number(number) => Literal::Number(number),
                    _ => return syntax(line, format!("{sign} isn't followed by a number")),
                }
            }
            _ => {
                return syntax(
                    line,
                    format!(
                        "the value {} isn't a literal; matchduck reads only text, numbers, hex values, and NULL",
                        token.describe()
                    ),
                );
            }
        };
        Ok(literal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "CREATE TABLE [dbo].Theater (\n\
          TheaterID int IDENTITY(1,1) NOT NULL,\n\
          Theater varchar(50)  NOT NULL,\n\
          Liefersperre bit  NOT NULL,\n\
          EDINr int  NULL,\n\
          Betreiberwechseldatum datetime  NULL,\n\
          Garantie numeric  NOT NULL,\n\
          TheaterChangeUID timestamp  NOT NULL,\n\
        )\n\
        \n\
        ALTER TABLE [dbo].Theater ADD CONSTRAINT PK__Theater__TheaterID PRIMARY KEY (TheaterID);\
        insert into [dbo].[Theater] ([TheaterID], [Theater], [Liefersperre], [EDINr], [Betreiberwechseldatum], [Garantie], [TheaterChangeUID]) \
        values (44, 'Mike''s Kino', 0, NULL, '2013-08-12T00:00:00.000Z', 0, X'00000000004fdce5');\n\
        insert into [dbo].[Theater] ([TheaterID], [Theater], [Liefersperre], [EDINr], [Betreiberwechseldatum], [Garantie], [TheaterChangeUID]) \
        values (45, 'Union', 1, 815, NULL, 12, X'00000000004fdce6');\n";

    fn text(value: &str) -> Literal {
        Literal::Text(value.into())
    }

    fn number(value: &str) -> Literal {
        Literal::Number(value.into())
    }

    fn only_table(sql: &str) -> Table {
        let mut tables = parse(sql).expect("parses");
        assert_eq!(tables.len(), 1);
        tables.remove(0)
    }

    fn error(sql: &str) -> String {
        parse(sql).expect_err("fails").to_string()
    }

    #[test]
    fn reads_the_columns_with_mapped_types_and_the_rows() {
        let table = only_table(SAMPLE);

        assert_eq!(table.name, "Theater");
        let columns: Vec<String> = table
            .columns
            .iter()
            .map(|column| format!("{} {}", column.name, column.data_type))
            .collect();
        assert_eq!(
            columns,
            [
                "TheaterID INTEGER",
                "Theater VARCHAR",
                "Liefersperre BOOLEAN",
                "EDINr INTEGER",
                "Betreiberwechseldatum TIMESTAMP",
                "Garantie DECIMAL(18,0)",
                "TheaterChangeUID BLOB"
            ]
        );
        assert_eq!(
            table.rows[0],
            [
                number("44"),
                text("Mike's Kino"),
                number("0"),
                Literal::Null,
                text("2013-08-12T00:00:00.000Z"),
                number("0"),
                Literal::Binary(vec![0, 0, 0, 0, 0, 0x4f, 0xdc, 0xe5]),
            ]
        );
        assert_eq!(table.rows.len(), 2);
    }

    #[test]
    fn maps_types_with_their_precision() {
        let mapped: Vec<String> = [
            ("BIGINT", vec![]),
            ("tinyint", vec![]),
            ("nvarchar", vec!["max".to_owned()]),
            ("uniqueidentifier", vec![]),
            ("smalldatetime", vec![]),
            ("date", vec![]),
            ("decimal", vec!["10".to_owned(), "2".to_owned()]),
            ("money", vec![]),
            ("real", vec![]),
            ("rowversion", vec![]),
            ("xml", vec![]),
        ]
        .iter()
        .map(|(tsql, arguments)| duckdb_type(tsql, arguments))
        .collect();

        assert_eq!(
            mapped,
            [
                "BIGINT",
                "SMALLINT",
                "VARCHAR",
                "VARCHAR",
                "TIMESTAMP",
                "DATE",
                "DECIMAL(10,2)",
                "DECIMAL(19,4)",
                "DOUBLE",
                "BLOB",
                "VARCHAR"
            ]
        );
    }

    #[test]
    fn strings_keep_quotes_line_breaks_and_statement_characters() {
        let table = only_table(
            "-- exported\nCREATE TABLE Kino (Name nvarchar(50), Notiz text)\n\
             /* rows\n follow */\n\
             INSERT INTO Kino VALUES ('Mike''s Kino', 'erste Zeile\r\nzweite; (Zeile)');\n\
             INSERT Kino VALUES (N'Kino Ä', '');",
        );

        assert_eq!(
            table.rows,
            [
                [text("Mike's Kino"), text("erste Zeile\r\nzweite; (Zeile)")],
                [text("Kino Ä"), text("")],
            ]
        );
    }

    #[test]
    fn reads_null_signed_and_decimal_numbers_hex_and_dates() {
        let table = only_table(
            "CREATE TABLE t (a int, b float, c decimal(5,2), d varbinary(8), e binary(2), f datetime, g int)\n\
             INSERT INTO t VALUES (-12, 1.5e3, -0.25, X'00ff', 0xABC, '2013-08-12T00:00:00.000Z', +7)\n\
             INSERT INTO t VALUES (NULL, .5, 3, 0x, null, NULL, 0)",
        );

        assert_eq!(
            table.rows,
            [
                [
                    number("-12"),
                    number("1.5e3"),
                    number("-0.25"),
                    Literal::Binary(vec![0x00, 0xff]),
                    Literal::Binary(vec![0x0a, 0xbc]),
                    text("2013-08-12T00:00:00.000Z"),
                    number("7"),
                ],
                [
                    Literal::Null,
                    number(".5"),
                    number("3"),
                    Literal::Binary(vec![]),
                    Literal::Null,
                    Literal::Null,
                    number("0"),
                ],
            ]
        );
    }

    #[test]
    fn reads_multi_row_values_and_column_lists_in_any_order() {
        let table = only_table(
            "CREATE TABLE [dbo].[Ort] ([OrtID] int NOT NULL, [Ort] varchar(50) DEFAULT (''), Notiz varchar(255) NULL, \
             CONSTRAINT PK_Ort PRIMARY KEY (OrtID))\n\
             GO\nSET IDENTITY_INSERT [dbo].[Ort] ON\nGO\n\
             INSERT INTO dbo.Ort VALUES (1, 'Berlin', 'a'), (2, 'Köln', NULL);\n\
             INSERT INTO [dbo].[ort] ([Ort], [ortid]) VALUES ('Bonn', 3)",
        );

        assert_eq!(
            table.columns.iter().map(|column| column.name.as_str()).collect::<Vec<_>>(),
            ["OrtID", "Ort", "Notiz"]
        );
        assert_eq!(
            table.rows,
            [
                [number("1"), text("Berlin"), text("a")],
                [number("2"), text("Köln"), Literal::Null],
                [number("3"), text("Bonn"), Literal::Null],
            ]
        );
    }

    #[test]
    fn a_file_can_hold_several_tables() {
        let tables = parse(
            "CREATE TABLE Ort (OrtID int);\nCREATE TABLE Adresse (AdresseID int, OrtID int);\n\
             INSERT INTO Adresse VALUES (1, 2);",
        )
        .unwrap();

        let summary: Vec<(String, usize)> = tables
            .into_iter()
            .map(|table| (table.name, table.rows.len()))
            .collect();
        assert_eq!(summary, [("Ort".to_owned(), 0), ("Adresse".to_owned(), 1)]);
    }

    #[test]
    fn a_function_call_as_a_value_fails_with_its_line() {
        assert_eq!(
            error("CREATE TABLE t (a int, b datetime)\n\nINSERT INTO t VALUES (1,\n getdate())"),
            "line 4: the value getdate isn't a literal; matchduck reads only text, numbers, hex values, and NULL"
        );
    }

    #[test]
    fn rows_without_create_table_fail() {
        assert_eq!(
            error("CREATE TABLE Ort (OrtID int)\nINSERT INTO [dbo].[Theater] VALUES (1)"),
            "has rows for Theater but no CREATE TABLE for it; export the table with its structure"
        );
        assert_eq!(
            error("SET NOCOUNT ON;"),
            "has no CREATE TABLE statement; export the table with its structure"
        );
    }

    #[test]
    fn mismatched_rows_and_unclosed_strings_fail_with_their_line() {
        assert_eq!(
            error("CREATE TABLE t (a int, b int)\nINSERT INTO t VALUES (1)"),
            "line 2: a row for t has 1 values for 2 columns"
        );
        assert_eq!(
            error("CREATE TABLE t (a int)\nINSERT INTO t (b) VALUES (1)"),
            "line 2: t has no column b"
        );
        assert_eq!(
            error("CREATE TABLE t (a varchar(5))\nINSERT INTO t VALUES ('open\n"),
            "line 2: a string isn't closed"
        );
        assert_eq!(
            error("CREATE TABLE t (a int)\nINSERT INTO t VALUES (X'00')"),
            "line 2: the column a is INTEGER in DuckDB, but its value is a hex literal"
        );
    }

    #[test]
    fn decodes_byte_order_marks_and_falls_back_to_windows_1252() {
        let decoded = |bytes: &[u8]| {
            let (text, encoding) = decode(bytes).unwrap();
            format!("{text} {}", serde_json::to_value(encoding).unwrap())
        };

        assert_eq!(decoded(b"\xEF\xBB\xBFK\xC3\xB6ln"), "Köln \"UTF-8\"");
        assert_eq!(decoded(b"\xFF\xFEK\x00\xF6\x00l\x00n\x00"), "Köln \"UTF-16\"");
        assert_eq!(decoded(b"K\xF6ln \x80 \x84"), "Köln € „ \"Latin-1\"");
    }
}

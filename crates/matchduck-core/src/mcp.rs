//! A Model Context Protocol server over the `Session`: Claude Code runs SQL in the
//! app's DuckDB through it. JSON-RPC 2.0 messages in, responses out; the HTTP
//! transport lives in the mcp-http crate.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::{ROW_LIMIT, Session};
use crate::error::{Error, Result};

const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "matchduck is a desktop app with a DuckDB database. The user imports \
CSV files into it, one table per file, named after the file. The query tool runs one SQL \
statement in that database, in DuckDB's dialect, and returns the columns and rows as JSON. To \
see the tables, query information_schema.columns or run SHOW ALL TABLES. Relations between \
tables are foreign keys; list them with SELECT * FROM duckdb_constraints(). matchduck manages \
all primary, unique, and foreign keys itself, so don't change them. The view matching_matrix \
pairs SHARC Kino IDs (sharc_kino_id) with each customer's theater ID, one column per customer; \
its pairs are in matchduck_matches, ambiguous candidates in matchduck_unresolved. Changes you make with the \
query tool are saved in the user's database.";

/// The answer to one JSON-RPC message; None for notifications, which get no answer.
pub fn handle_message(session: &Session, message: &Value) -> Option<Value> {
    let id = message.get("id")?.clone();
    let method = message.get("method").and_then(Value::as_str)?;
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => Ok(initialize(&params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => Ok(call_tool(session, &params)),
        unknown => Err(format!("method not found: {unknown}")),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(message) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": message }
        }),
    })
}

fn initialize(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    let version = requested
        .filter(|version| PROTOCOL_VERSIONS.contains(version))
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "matchduck", "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS
    })
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "query",
            "description": format!(
                "Runs one SQL statement in the app's DuckDB and returns {{columns, rows, truncated}} as JSON. \
                 At most {ROW_LIMIT} rows come back; truncated is true when there were more. \
                 Dates and times are ISO 8601 text; decimals and integers beyond 2^53 are text."
            ),
            "inputSchema": {
                "type": "object",
                "properties": { "sql": { "type": "string" } },
                "required": ["sql"]
            }
        }
    ])
}

#[derive(Deserialize)]
struct QueryInput {
    sql: String,
}

/// Tool failures are results with `isError`, so the model sees the message and can react.
fn call_tool(session: &Session, params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
    match run_tool(session, name, arguments) {
        Ok(text) => json!({ "content": [{ "type": "text", "text": text }], "isError": false }),
        Err(error) => json!({
            "content": [{ "type": "text", "text": error.to_string() }],
            "isError": true
        }),
    }
}

fn run_tool(session: &Session, name: &str, arguments: Value) -> Result<String> {
    match name {
        "query" => {
            let input: QueryInput =
                serde_json::from_value(arguments).map_err(|source| Error::InvalidArguments {
                    command: format!("tool {name}"),
                    source,
                })?;
            serde_json::to_string(&session.query(&input.sql)?).map_err(Error::Serialize)
        }
        unknown => Err(Error::UnknownCommand(format!("tool {unknown}"))),
    }
}

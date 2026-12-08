//! matchduck's core: one DuckDB database file behind a command dispatcher. No Tauri in
//! here; the shell and the dev server only forward commands to [`Session::handle`],
//! and the MCP endpoint reaches the same session through [`mcp::handle_message`].

mod api;
mod catalog;
mod database;
mod error;
mod file_import;
mod json_file;
mod matching;
mod matrix;
pub mod mcp;
mod relations;
mod result_json;
mod settings;
mod sql_dump;
mod tables;

pub use api::Session;
pub use error::{Error, Result};

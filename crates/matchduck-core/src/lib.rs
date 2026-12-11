//! matchduck's core: one DuckDB database file behind a command dispatcher. No Tauri in
//! here; the shell and the dev server only forward commands to [`Session::handle`],
//! and the MCP endpoint reaches the same session through [`mcp::handle_message`].

mod api;
mod backup;
mod catalog;
mod database;
mod decisions_file;
mod detail_facts;
mod error;
mod export;
mod file_import;
mod fill;
mod fill_details;
mod json_file;
mod knowledge;
mod matching;
mod matrix;
pub mod mcp;
mod reference;
mod reference_details;
mod relations;
mod result_json;
mod settings;
mod sql_dump;
mod tables;
mod theater_source;
mod transfer;

pub use api::Session;
pub use error::{Error, Result};

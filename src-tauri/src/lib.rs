//! Thin Tauri shell: one `call` command forwards to matchduck-core's `Session`,
//! the same entry point the dev server and the MCP endpoint use.

mod team;
use std::sync::{Arc, Mutex};

use matchduck_core::Session;
use serde_json::Value;
use tauri::Manager;

/// Async so Tauri keeps it off the main thread; a query over large files takes a while.
#[tauri::command]
async fn call(
    session: tauri::State<'_, Arc<Session>>,
    command: String,
    args: Value,
) -> Result<Value, String> {
    let session = Arc::clone(&session);
    tauri::async_runtime::spawn_blocking(move || {
        // Debug builds log every command, so a command that never returns shows in the terminal.
        let started = std::time::Instant::now();
        if cfg!(debug_assertions) {
            eprintln!("→ {command}");
        }
        let result = session
            .handle(&command, args)
            .map_err(|error| error.to_string());
        if cfg!(debug_assertions) {
            let outcome = if result.is_ok() { "ok" } else { "error" };
            eprintln!("← {command} {outcome} after {:?}", started.elapsed());
        }
        result
    })
    .await
    .map_err(|error| format!("command failed: {error}"))?
}

/// `MATCHDUCK_MCP_PORT`, else the dev server's port, so Claude Code's MCP config fits both.
fn mcp_port() -> u16 {
    std::env::var("MATCHDUCK_MCP_PORT")
        .ok()
        .and_then(|port| port.parse().ok())
        .unwrap_or(mcp_http::DEFAULT_PORT)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(Mutex::new(team::Team::default())))
        .setup(|app| {
            let port = mcp_port();
            let session = Session::open(app.path().app_data_dir()?)?
                .with_mcp_url(format!("http://127.0.0.1:{port}/mcp"))?;
            let session = Arc::new(session);
            // Without the MCP server (port taken, e.g. by the dev server) the app still works.
            if let Err(message) = mcp_http::spawn(Arc::clone(&session), port) {
                eprintln!("MCP server not started: {message}");
            }
            app.manage(session);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            call,
            team::team_connect,
            team::team_request,
            team::team_disconnect,
            team::team_discover
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Tauri application");
}

//! Keep pairing material and the authenticated socket in this desktop process.
//! The outbox retries requests by event ID, never blindly on a second server.
use serde_json::Value;
use std::sync::{Arc, Mutex};
use team_wire::Client;

#[derive(Default)]
pub(crate) struct Team {
    link: Option<(String, String, Option<Client>)>,
}

const CERTIFICATE: &str = env!("MATCHDUCK_OFFICE_CERT");

fn connect(address: &str, credential: &str) -> Result<Client, String> {
    if credential.starts_with("md1.") {
        Client::connect(address, credential)
    } else {
        Client::connect_password(address, CERTIFICATE, credential)
    }
}

type State<'a> = tauri::State<'a, Arc<Mutex<Team>>>;

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn team_discover() -> Result<Vec<String>, String> {
    blocking(team_wire::discover).await
}

#[tauri::command]
pub(crate) async fn team_connect(
    state: State<'_>,
    address: String,
    pairing: String,
) -> Result<Option<String>, String> {
    let state = Arc::clone(&state);
    blocking(move || {
        let mut team = state.lock().map_err(|_| "Team state unavailable")?;
        team.link = None;
        let client = connect(&address, &pairing)?;
        let scope = (!pairing.starts_with("md1.")).then(|| CERTIFICATE.to_owned());
        team.link = Some((address, pairing, Some(client)));
        Ok(scope)
    })
    .await
}

#[tauri::command]
pub(crate) async fn team_disconnect(state: State<'_>) -> Result<(), String> {
    let state = Arc::clone(&state);
    blocking(move || {
        state.lock().map_err(|_| "Team state unavailable")?.link = None;
        Ok(())
    })
    .await
}

#[tauri::command]
pub(crate) async fn team_request(state: State<'_>, command: Value) -> Result<Value, String> {
    let state = Arc::clone(&state);
    blocking(move || {
        let mut team = state.lock().map_err(|_| "Team state unavailable")?;
        let (address, pairing, slot) = team.link.as_mut().ok_or("Connect to a team first")?;
        let mut socket = match slot.take() {
            Some(client) => client,
            None => connect(address, pairing)?,
        };
        let result = socket.request(&command)?;
        *slot = Some(socket);
        Ok(result)
    })
    .await
}

//! Serves the MCP endpoint (`POST /mcp`) on 127.0.0.1 for the dev server and the Tauri app.
//! Only requests from this machine's own pages and tools, with the token, are answered.

use std::sync::Arc;
use std::thread;

use matchduck_core::Session;
use matchduck_core::mcp::handle_message;
use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server};

pub const DEFAULT_PORT: u16 = 8817;
/// Vite's dev server; its proxy forwards the UI's API calls with the page's Host and Origin.
const UI_PORT: u16 = 1450;

/// Guards against web pages reaching the endpoint: browsers send an Origin header on
/// cross-site requests, and DNS rebinding shows up as a foreign Host header.
pub fn is_local_request(request: &Request, port: u16) -> bool {
    let authorities: Vec<String> = [port, UI_PORT]
        .iter()
        .flat_map(|port| [format!("127.0.0.1:{port}"), format!("localhost:{port}")])
        .collect();
    let host_is_local = header(request, "Host").is_some_and(|host| authorities.contains(&host));
    let origin_is_local = header(request, "Origin").is_none_or(|origin| {
        authorities
            .iter()
            .any(|authority| origin == format!("http://{authority}"))
    });
    host_is_local && origin_is_local
}

/// Answers one `/mcp` request. The token is read per request, so a regenerated token applies at once.
pub fn handle_mcp(session: &Session, mut request: Request) -> std::io::Result<()> {
    if request.method() != &Method::Post {
        return request.respond(json_response(405, &json!({ "error": "use POST" })));
    }
    let token = match session.mcp_token() {
        Ok(token) => token,
        Err(error) => {
            return request.respond(json_response(500, &json!({ "error": error.to_string() })));
        }
    };
    let expected = format!("Bearer {token}");
    if header(&request, "Authorization").as_deref() != Some(expected.as_str()) {
        return request.respond(json_response(
            401,
            &json!({ "error": "missing or wrong bearer token; see the start view of matchduck" }),
        ));
    }
    let mut body = String::new();
    request.as_reader().read_to_string(&mut body)?;
    let message: Value = match serde_json::from_str(&body) {
        Ok(message) => message,
        Err(error) => {
            let parse_error = json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32700, "message": error.to_string() }
            });
            return request.respond(json_response(400, &parse_error));
        }
    };
    match handle_message(session, &message) {
        Some(answer) => request.respond(json_response(200, &answer)),
        // Notifications are acknowledged without a body, as the streamable HTTP transport says.
        None => request.respond(Response::from_string("").with_status_code(202)),
    }
}

/// Serves only `/mcp` on its own thread; the Tauri app uses this, the dev server routes `/mcp` itself.
pub fn spawn(session: Arc<Session>, port: u16) -> Result<(), String> {
    let address = format!("127.0.0.1:{port}");
    let server =
        Server::http(&address).map_err(|error| format!("cannot listen on {address}: {error}"))?;
    thread::spawn(move || {
        for request in server.incoming_requests() {
            let result = if !is_local_request(&request, port) {
                request.respond(json_response(
                    403,
                    &json!({ "error": "only local requests" }),
                ))
            } else if request.url() == "/mcp" {
                handle_mcp(&session, request)
            } else {
                request.respond(json_response(404, &json!({ "error": "not found" })))
            };
            if let Err(error) = result {
                eprintln!("failed to answer MCP request: {error}");
            }
        }
    });
    Ok(())
}

pub fn json_response(status: u16, value: &Value) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_data(value.to_string().into_bytes())
        .with_status_code(status)
        .with_header(
            Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
                .expect("static header is valid"),
        )
}

fn header(request: &Request, name: &str) -> Option<String> {
    request
        .headers()
        .iter()
        .find(|header| header.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|header| header.value.as_str().to_owned())
}

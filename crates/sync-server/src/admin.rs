//! Single-user administration. Serve the embedded page and a read-only snapshot
//! on loopback. Mutations are serialized and require the current audit revision.
use super::*;
use std::io::Read;
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Request, Response, Server};

fn revision(db: &Connection) -> Result<i64> {
    Ok(
        db.query_row("SELECT coalesce(max(id),0) FROM audit", [], |row| {
            row.get(0)
        })?,
    )
}

fn snapshot(db: &Connection) -> Result<String> {
    Ok(db.query_row(
        r#"
    SELECT json_object(
        'revision',(SELECT coalesce(max(id),0) FROM audit),
        'records',json((SELECT json_group_array(json_object(
            'rowid',r.rowid,'group_id',r.group_id,'state',g.state,'uuid',c.uuid,
            'display_id',CASE WHEN c.id IS NOT NULL THEN printf('MD-%06d',c.id) END,
            'customer',r.customer,'theater_id',r.theater_id,'ffa',r.ffa,
            'origin',r.origin,'status',r.status,'name',r.evidence->>'name',
            'street',r.evidence->>'street','postal_code',r.evidence->>'postal_code',
            'city',r.evidence->>'city','source',r.evidence->>'source',
            'decision',r.evidence->>'decision','decided_by',r.evidence->>'decided_by',
            'decided_at',r.evidence->>'decided_at','decision_number',r.evidence->>'decision_number',
            'note',r.evidence->>'note','confirmed',r.evidence->'confirmed'))
            FROM records r JOIN match_groups g USING(group_id)
            LEFT JOIN cinemas c ON g.cinema_uuid=c.uuid)),
        'suggestions',json((SELECT json_group_array(json_object(
            'display_id',display_id,'customer',customer,'theater_id',theater_id,'ffa',ffa))
            FROM suggestions)),
        'audit',json((SELECT json_group_array(json_object('id',id,'at',at,'action',action))
            FROM (SELECT id,at,action FROM audit ORDER BY id DESC LIMIT 100)))
    )"#,
        [],
        |r| r.get(0),
    )?)
}

fn header<'a>(req: &'a Request, name: &'static str) -> Option<&'a str> {
    req.headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str())
}

fn send(req: Request, status: u16, body: &str, html: bool) -> std::io::Result<()> {
    let mime = if html {
        "text/html; charset=utf-8"
    } else {
        "application/json"
    };
    let mut res = Response::from_data(body.as_bytes().to_vec()).with_status_code(status);
    for (key, value) in [
        ("Content-Type", mime),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        (
            "Content-Security-Policy",
            "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
    ] {
        res.add_header(Header::from_bytes(key, value).unwrap());
    }
    req.respond(res)
}

fn error(req: Request, status: u16, msg: &str) -> std::io::Result<()> {
    send(req, status, &json!({"error":msg}).to_string(), false)
}

fn handle(
    db: &mut Connection,
    mut req: Request,
    address: &str,
    cache: &mut Option<String>,
    team: &Mutex<team::Team>,
) -> Result<()> {
    if header(&req, "Host") != Some(address)
        || header(&req, "Origin").is_some_and(|o| o != format!("http://{address}"))
    {
        return Ok(error(req, 403, "Use the local admin address")?);
    }
    match (req.method(), req.url()) {
        (&Method::Get, "/") => send(req, 200, include_str!("admin.html"), true)?,
        (&Method::Get, url) if url.starts_with("/api/team?after=") => {
            let Ok(after) = url.trim_start_matches("/api/team?after=").parse::<i64>() else {
                return Ok(error(req, 400, "Invalid cursor")?);
            };
            let data = team
                .lock()
                .map_err(|_| "Team unavailable")?
                .dashboard(after);
            match data {
                Ok(data) => send(req, 200, &data.to_string(), false)?,
                Err(e) => error(req, 400, &e.to_string())?,
            }
        }
        (&Method::Get, "/api/state") => {
            if cache.is_none() {
                *cache = Some(snapshot(db)?);
            }
            send(req, 200, cache.as_deref().unwrap(), false)?;
        }
        (&Method::Post, "/api/action") => {
            if header(&req, "X-Matchduck") != Some("1") {
                return Ok(error(req, 403, "Missing action header")?);
            }
            let mut bytes = Vec::new();
            req.as_reader().take(65537).read_to_end(&mut bytes)?;
            if bytes.len() > 65536 {
                return Ok(error(req, 413, "Too many rows selected")?);
            }
            let Ok(command) = serde_json::from_slice::<Value>(&bytes) else {
                return Ok(error(req, 400, "Invalid action")?);
            };
            if command["revision"].as_i64() != Some(revision(db)?) {
                return Ok(error(
                    req,
                    409,
                    "Another change was saved. Reload the page before retrying.",
                )?);
            }
            match identity::apply(db, &command) {
                Ok(result) => {
                    *cache = None;
                    send(req, 200, &result.to_string(), false)?;
                }
                Err(e) => error(req, 422, &e.to_string())?,
            }
        }
        _ => error(req, 404, "Unknown endpoint")?,
    }
    Ok(())
}

pub(super) fn serve(
    db: &mut Connection,
    port: u16,
    path: &Path,
    bind: Option<std::net::SocketAddr>,
) -> Result<()> {
    let address = format!("127.0.0.1:{port}");
    let server = Server::http(&address).map_err(|e| e.to_string())?;
    let team = Arc::new(Mutex::new(team::Team::open(path, bind.is_some())?));
    let mut cache = Some(snapshot(db)?);
    if let Some(addr) = bind {
        let handler = Arc::clone(&team);
        let mut credentials = path.as_os_str().to_owned();
        credentials.push(".pairing");
        team_wire::serve(
            addr,
            Path::new(&credentials),
            Arc::new(move |id, command| match handler.lock() {
                Ok(mut team) => team.handle(id, command),
                Err(_) => json!({"error":"Team unavailable"}),
            }),
        )?;
    }
    println!("Matchduck administration at http://{address}/ (Ctrl+C to stop)");
    for req in server.incoming_requests() {
        if let Err(e) = handle(db, req, &address, &mut cache, &team) {
            eprintln!("Admin request failed: {e}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrate_pilot_preserves_ids_and_blocks_parallel_update() -> Result<()> {
        let dir = Scratch::new()?;
        let path = dir.0.join("old.sqlite");
        let db = Connection::open(&path)?;
        db.execute_batch(include_str!("schema.sql"))?;
        db.execute_batch(
            "INSERT INTO cinemas(uuid) VALUES ('keep');
        INSERT INTO match_groups VALUES (0,'linked','keep');
        INSERT INTO records VALUES (0,'A','12',NULL,'','none','{\"name\":\"Gloria\"}');",
        )?;
        drop(db);
        {
            let (_guard, db) = existing(&path)?;
            assert!(existing(&path).is_err());
            let data: Value = serde_json::from_str(&snapshot(&db)?)?;
            assert_eq!(data["records"][0]["uuid"], "keep");
            assert_eq!(data["records"][0]["display_id"], "MD-000001");
            assert_eq!(data["records"][0]["name"], "Gloria");
            assert_eq!(data["revision"], 0);
        }
        existing(&path)?;
        Ok(())
    }
}

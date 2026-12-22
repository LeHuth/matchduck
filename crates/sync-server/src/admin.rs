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
        concat!("WITH priority AS (", include_str!("review_priority.sql"), r#")
    SELECT json_object(
        'priority',json((SELECT json_group_object(group_id,targets) FROM priority)),
        'discrepancies',json((SELECT json_group_array(group_id) FROM (
            SELECT group_id FROM records GROUP BY group_id
            HAVING count(customer)>0 AND (max(status='differs') OR
                (count(DISTINCT ffa)>1 AND count(CASE WHEN customer IS NOT NULL THEN ffa END)>0))
        ))),
        'revision',(SELECT coalesce(max(id),0) FROM audit),
        'records',json((SELECT json_group_array(json_object(
            'rowid',r.rowid,'group_id',r.group_id,'state',g.state,'uuid',c.uuid,
            'display_id',CASE WHEN c.id IS NOT NULL THEN printf('MD-%06d',c.id) END,
            'customer',r.customer,'theater_id',r.theater_id,'ffa',CASE WHEN r.customer IS NULL OR g.cinema_uuid IS NULL THEN r.ffa END,
            'origin',r.origin,'status',r.status,'name',r.evidence->>'name',
            'street',r.evidence->>'street','postal_code',r.evidence->>'postal_code',
            'city',r.evidence->>'city','source',r.evidence->>'source',
            'decision',r.evidence->>'decision','decided_by',r.evidence->>'decided_by',
            'decided_at',r.evidence->>'decided_at',
            'note',r.evidence->>'note','confirmed',r.evidence->'confirmed'))
            FROM records r JOIN match_groups g USING(group_id)
            LEFT JOIN cinemas c ON g.cinema_uuid=c.uuid)),
        'conflicts',json((SELECT json_group_array(group_id) FROM reference_state WHERE approved IS NULL)),
        'suggestions',json((SELECT json_group_array(json_object(
            'display_id',display_id,'customer',customer,'theater_id',theater_id,'ffa',ffa))
            FROM suggestions)),
        'audit',json((SELECT json_group_array(json_object('id',id,'at',at,'action',action,'info',CASE WHEN action='regroup' THEN json_extract(details,'$.linked')||' new identities' WHEN action='reference' THEN json_extract(details,'$.actor')||' · FFA '||json_extract(details,'$.ffa')||' · '||json_extract(details,'$.source') END))
            FROM (SELECT id,at,action,details FROM audit ORDER BY id DESC LIMIT 100)))
    )"#),
        [],
        |r| r.get(0),
    )?)
}

fn assessments(db: &Connection) -> Result<String> {
    // assessments.py creates the table on first use, so older directories lack it.
    let exists: bool = db.query_row(
        "SELECT count(*)>0 FROM sqlite_master WHERE type='table' AND name='ai_assessments'",
        [],
        |row| row.get(0),
    )?;
    if !exists {
        return Ok("[]".into());
    }
    Ok(db.query_row(
        r#"SELECT json_group_array(json_object(
            'id',id,'group_id',group_id,'created_at',created_at,'model',model,
            'confidence',confidence,'evidence',json(evidence),'recommendation',json(recommendation)))
        FROM ai_assessments a
        WHERE id=(SELECT max(id) FROM ai_assessments b WHERE b.group_id=a.group_id)"#,
        [],
        |row| row.get(0),
    )?)
}

// Dashboard preferences must not advance the directory revision or break
// the undo history for cinema corrections.
fn progress_settings(db: &Connection) -> Result<String> {
    if !db.table_exists(None, "progress_settings")? {
        return Ok("[]".into());
    }
    Ok(db.query_row(
        "SELECT json_group_array(json_object('customer',customer,'included',included,'reviewer',reviewer))
         FROM progress_settings", [], |row| row.get(0),
    )?)
}

fn save_progress(db: &mut Connection, command: &Value) -> Result<()> {
    let rows = command.as_array().ok_or("Expected customer settings")?;
    let tx = db.transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS progress_settings (
        customer TEXT PRIMARY KEY COLLATE NOCASE, included INTEGER NOT NULL, reviewer TEXT NOT NULL
    )",
    )?;
    for row in rows {
        let customer = row["customer"].as_str().ok_or("Missing customer")?;
        let included = row["included"].as_bool().ok_or("Missing selection")?;
        let reviewer = row["reviewer"]
            .as_str()
            .map(str::trim)
            .filter(|s| s.chars().count() <= 60 && !s.chars().any(char::is_control))
            .ok_or("Invalid reviewer name")?;
        if tx.execute("INSERT INTO progress_settings(customer,included,reviewer)
            SELECT customer,?2,?3 FROM records WHERE customer=?1 LIMIT 1
            ON CONFLICT(customer) DO UPDATE SET included=excluded.included,reviewer=excluded.reviewer",
            params![customer,included,reviewer])? != 1 {
            return Err("Unknown customer. Refresh the dashboard.".into());
        }
    }
    tx.commit()?;
    Ok(())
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
    cache: &mut Option<(i64, String)>,
    team: &Mutex<team::Team>,
) -> Result<()> {
    if header(&req, "Host") != Some(address)
        || header(&req, "Origin").is_some_and(|o| o != format!("http://{address}"))
    {
        return Ok(error(req, 403, "Use the local admin address")?);
    }
    match (req.method(), req.url()) {
        (&Method::Get, "/") => send(
            req,
            200,
            &include_str!("admin.html").replace("/* PROGRESS */", include_str!("progress.js")),
            true,
        )?,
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
            let current = revision(db)?;
            if cache.as_ref().map(|c| c.0) != Some(current) {
                *cache = Some((current, snapshot(db)?));
            }
            send(req, 200, &cache.as_ref().unwrap().1, false)?;
        }
        (&Method::Get, "/api/assessments") => send(req, 200, &assessments(db)?, false)?,
        (&Method::Get, "/api/progress") => send(req, 200, &progress_settings(db)?, false)?,
        (&Method::Post, "/api/action" | "/api/progress") => {
            if header(&req, "X-Matchduck") != Some("1") {
                return Ok(error(req, 403, "Missing action header")?);
            }
            let mut bytes = Vec::new();
            req.as_reader().take(65537).read_to_end(&mut bytes)?;
            if bytes.len() > 65536 {
                return Ok(error(req, 413, "Request too large")?);
            }
            let Ok(command) = serde_json::from_slice::<Value>(&bytes) else {
                return Ok(error(req, 400, "Invalid action")?);
            };
            if req.url() == "/api/progress" {
                match save_progress(db, &command) {
                    Ok(()) => send(req, 200, &progress_settings(db)?, false),
                    Err(e) => error(req, 422, &e.to_string()),
                }?;
                return Ok(());
            }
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
    let mut cache = Some((revision(db)?, snapshot(db)?));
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
    fn progress_preferences_are_atomic_and_separate_from_identity_history() -> Result<()> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch(include_str!("schema.sql"))?;
        db.execute_batch(include_str!("migration.sql"))?;
        db.execute_batch(
            "INSERT INTO match_groups VALUES (1,'unlinked',NULL);
            INSERT INTO records VALUES (1,'FilmAgentin','1',NULL,'','review','{}');",
        )?;
        assert_eq!(progress_settings(&db)?, "[]");
        let mut rows = json!([{"customer":"FILMAGENTIN","reviewer":" Anna ","included":false}]);
        save_progress(&mut db, &rows)?;
        let saved: Value = serde_json::from_str(&progress_settings(&db)?)?;
        assert_eq!(
            saved,
            json!([{"customer":"FilmAgentin","reviewer":"Anna","included":0}])
        );
        rows[0]["included"] = json!(true);
        rows.as_array_mut()
            .unwrap()
            .push(json!({"customer":"unknown","reviewer":"","included":true}));
        assert!(save_progress(&mut db, &rows).is_err());
        assert_eq!(
            serde_json::from_str::<Value>(&progress_settings(&db)?)?,
            saved
        );
        assert_eq!(revision(&db)?, 0);
        Ok(())
    }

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

    #[test]
    fn assessments_list_latest_recommendation_per_group() -> Result<()> {
        let db = Connection::open_in_memory()?;
        assert_eq!(assessments(&db)?, "[]");
        db.execute_batch(
            r#"CREATE TABLE ai_assessments(id INTEGER PRIMARY KEY,group_id INTEGER,fingerprint TEXT,
                created_at TEXT,model TEXT,confidence TEXT,evidence TEXT,recommendation TEXT);
            INSERT INTO ai_assessments VALUES
                (1,7,'old','2026-12-21 10:00:00','m','low','{}','{"clusters":[[1,2]]}'),
                (2,7,'new','2026-12-21 11:00:00','m','high','{}','{"clusters":[[1]]}'),
                (3,8,'other','2026-12-21 11:00:00','m','medium','{"records":[]}','{}');"#,
        )?;
        let data: Value = serde_json::from_str(&assessments(&db)?)?;
        let mut ids: Vec<i64> = data
            .as_array()
            .ok_or("Expected a list")?
            .iter()
            .filter_map(|assessment| assessment["id"].as_i64())
            .collect();
        ids.sort();
        assert_eq!(ids, [2, 3]);
        let latest = data
            .as_array()
            .ok_or("Expected a list")?
            .iter()
            .find(|assessment| assessment["group_id"] == 7)
            .ok_or("Missing group 7")?;
        assert_eq!(latest["recommendation"]["clusters"], json!([[1]]));
        Ok(())
    }
}

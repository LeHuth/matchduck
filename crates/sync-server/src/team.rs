//! Decision journal separate from immutable customer snapshots and admin undo.
//! A decision belongs to one customer theater. A verified identity lets peers
//! see the evidence, but never changes another customer's export.
use super::*;
use rusqlite::OptionalExtension;
use std::time::{Duration, Instant};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS team_events (
    id INTEGER PRIMARY KEY,
    event_id TEXT UNIQUE NOT NULL,
    customer TEXT COLLATE NOCASE NOT NULL,
    theater_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    payload TEXT NOT NULL,
    UNIQUE(customer,theater_id,revision)
);
CREATE INDEX IF NOT EXISTS team_membership ON match_groups(cinema_uuid);
";
struct Presence {
    value: Value,
    seen: Instant,
}

pub(super) struct Team {
    db: Connection,
    clients: BTreeMap<String, Presence>,
    enabled: bool,
}

fn field<'a>(command: &'a Value, key: &str) -> Result<&'a str> {
    command[key]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control))
        .ok_or_else(|| format!("Invalid {key}").into())
}

fn timestamp(db: &Connection) -> Result<String> {
    Ok(
        db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |row| {
            row.get(0)
        })?,
    )
}

impl Team {
    pub fn open(path: &Path, enabled: bool) -> Result<Self> {
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.execute_batch("PRAGMA trusted_schema=OFF;")?;
        db.execute_batch(SCHEMA)?;
        Ok(Self {
            db,
            clients: BTreeMap::new(),
            enabled,
        })
    }

    fn expire(&mut self) {
        self.clients
            .retain(|_, p| p.seen.elapsed() < Duration::from_secs(30));
    }

    pub fn dashboard(&mut self, after: i64) -> Result<Value> {
        self.expire();
        let mut response = self.history(after)?;
        response["clients"] =
            Value::Array(self.clients.values().map(|p| p.value.clone()).collect());
        response["enabled"] = json!(self.enabled);
        Ok(response)
    }

    fn history(&self, after: i64) -> Result<Value> {
        if after < 0 {
            return Err("Invalid cursor".into());
        }
        let tx = self.db.unchecked_transaction()?;
        let directory_revision: i64 =
            tx.query_row("SELECT coalesce(max(id),0) FROM audit", [], |r| r.get(0))?;
        let mut events = vec![];
        let mut cursor = after;
        let mut more = false;
        {
            let mut query = tx.prepare_cached(
                "SELECT id,payload FROM team_events WHERE id>? ORDER BY id LIMIT 501",
            )?;
            let mut rows = query.query([after])?;
            while let Some(row) = rows.next()? {
                if events.len() == 500 {
                    more = true;
                    break;
                }
                cursor = row.get(0)?;
                let mut event: Value = serde_json::from_str(&row.get::<_, String>(1)?)?;
                event["id"] = json!(cursor);
                // After a split or unlink, never suggest an old decision to the wrong venue.
                event["targets"] = targets(&tx, &event)?;
                events.push(event);
            }
        }
        tx.commit()?;
        Ok(
            json!({"events":events,"cursor":cursor,"hasMore":more,"directoryRevision":directory_revision}),
        )
    }

    pub fn handle(&mut self, id: String, command: Value) -> Value {
        match self.process(id, &command) {
            Ok(response) => response,
            Err(e) => json!({"error":e.to_string()}),
        }
    }

    fn process(&mut self, id: String, command: &Value) -> Result<Value> {
        let kind = field(command, "type")?;
        if kind == "disconnect" {
            self.clients.remove(&id);
            return Ok(json!({}));
        }
        if !matches!(kind, "poll" | "decide") {
            return Err("Unknown team request".into());
        }
        self.expire();
        let name = field(command, "name")?;
        let customer = if kind == "poll" && command["customer"] == "" {
            ""
        } else {
            field(command, "customer")?
        };
        let now = timestamp(&self.db)?;
        let client = self.clients.entry(id.clone()).or_insert_with(|| Presence {
            seen: Instant::now(),
            value: json!({"id":id,"connectedAt":now}),
        });
        client.seen = Instant::now();
        client.value["name"] = json!(name);
        client.value["customer"] = json!(customer);
        client.value["lastSeen"] = json!(now);
        if kind == "poll" {
            let mut response = self.history(command["after"].as_i64().ok_or("Missing cursor")?)?;
            response["online"] = json!(self.clients.len());
            return Ok(response);
        }
        self.decide(command, name, customer)
    }

    fn decide(&mut self, cmd: &Value, actor: &str, customer: &str) -> Result<Value> {
        let event_id = Uuid::parse_str(field(cmd, "eventId")?)?.to_string();
        let theater = field(cmd, "theaterId")?;
        let action = field(cmd, "action")?;
        match action {
            "accept" if matches!(cmd["ffa"].as_i64(), Some(1..=9999999)) => {}
            "reject" | "clear" if cmd["ffa"].is_null() => {}
            _ => return Err("Expected accept with an FFA number, reject or clear".into()),
        }
        let expected = cmd["revision"].as_i64().ok_or("Missing revision")?;
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if let Some((id, raw)) = tx
            .query_row(
                "SELECT id,payload FROM team_events WHERE event_id=?",
                [&event_id],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?
        {
            let mut saved: Value = serde_json::from_str(&raw)?;
            if saved["actor"] != actor
                || saved["revision"].as_i64().and_then(|n| n.checked_sub(1)) != Some(expected)
                || ["customer", "theaterId", "action", "ffa"]
                    .iter()
                    .any(|k| saved[k] != cmd[k])
            {
                return Err("Event ID already used by another decision".into());
            }
            saved["id"] = json!(id);
            saved["targets"] = targets(&tx, &saved)?;
            return Ok(json!({"event":saved}));
        }
        let (name,uuid,display,original,status):(String,Option<String>,Option<String>,Option<i64>,String)=tx.query_row(
            "SELECT coalesce(r.evidence->>'name',''),c.uuid,
             CASE WHEN c.id IS NOT NULL THEN printf('MD-%06d',c.id) END,r.ffa,r.status
             FROM records r JOIN match_groups g USING(group_id) LEFT JOIN cinemas c ON g.cinema_uuid=c.uuid
             WHERE r.customer=? AND r.theater_id=?",params![customer,theater],
            |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional()?
            .ok_or("Import this customer and theater into the directory first")?;
        if matches!(status.as_str(), "hasNumber" | "closed" | "differs") {
            return Err("This theater is not eligible for a fill in the server snapshot".into());
        }
        let last=tx.query_row(
            "SELECT revision,payload FROM team_events WHERE customer=? AND theater_id=? ORDER BY revision DESC LIMIT 1",
            params![customer,theater], |r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?))).optional()?;
        let (revision, previous) = if let Some((rev, raw)) = last {
            let previous: Value = serde_json::from_str(&raw)?;
            (rev, previous["ffa"].as_i64())
        } else {
            (0, original)
        };
        if expected != revision {
            return Ok(
                json!({"error":"A newer decision exists for this theater","conflict":true,"revision":revision,"ffa":previous}),
            );
        }
        let mut event = json!({"actor":actor,"customer":customer,"theaterId":theater,"action":action,"ffa":cmd["ffa"],
            "name":name,"uuid":uuid,"cinema":display,"at":timestamp(&tx)?,"revision":revision+1,"previousFfa":previous});
        tx.execute("INSERT INTO team_events(event_id,customer,theater_id,revision,payload) VALUES (?,?,?,?,?)",
           params![event_id,customer,theater,revision+1,event.to_string()])?;
        event["id"] = json!(tx.last_insert_rowid());
        event["targets"] = targets(&tx, &event)?;
        tx.commit()?;
        Ok(json!({"event":event}))
    }
}

fn targets(db: &Connection, event: &Value) -> Result<Value> {
    let Some(uuid) = event["uuid"].as_str() else {
        return Ok(json!([]));
    };
    let mut q = db.prepare_cached(
        "SELECT b.customer,b.theater_id FROM records a JOIN match_groups g USING(group_id)
         JOIN records b ON b.group_id=a.group_id
         WHERE g.cinema_uuid=? AND a.customer=? AND a.theater_id=? AND b.customer<>a.customer
         ORDER BY b.customer",
    )?;
    let list = q
        .query_map(
            params![
                uuid,
                event["customer"].as_str(),
                event["theaterId"].as_str()
            ],
            |r| Ok(json!({"customer":r.get::<_,String>(0)?,"theaterId":r.get::<_,String>(1)?})),
        )?
        .collect::<rusqlite::Result<Vec<Value>>>()?;
    Ok(Value::Array(list))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn directory() -> Result<Scratch> {
        let dir = Scratch::new()?;
        let db = Connection::open(dir.0.join("test.sqlite"))?;
        db.execute_batch(include_str!("schema.sql"))?;
        db.execute_batch(include_str!("migration.sql"))?;
        db.execute_batch(
            "INSERT INTO cinemas(uuid) VALUES ('one');
             INSERT INTO match_groups VALUES (1,'linked','one'),(2,'unlinked',NULL);
             INSERT INTO records VALUES (1,'A','12',4321,'auto','auto','{\"name\":\"Gloria\"}'),
             (1,'B','43',NULL,'','none','{}'),(2,'C','12',NULL,'','none','{}');",
        )?;
        Ok(dir)
    }
    fn save() -> Value {
        json!({"type":"decide","eventId":Uuid::new_v4().to_string(),"name":"Anna","customer":"A","theaterId":"12","action":"accept","ffa":1234,"revision":0})
    }

    #[test]
    fn replay_conflict_and_reversal_survive_restart() -> Result<()> {
        let dir = directory()?;
        let path = dir.0.join("test.sqlite");
        let mut team = Team::open(&path, true)?;
        let cmd = save();
        let reply = team.handle("a".into(), cmd.clone());
        assert_eq!(reply["event"]["previousFfa"], 4321, "{reply}");
        assert_eq!(
            reply["event"]["targets"],
            json!([{"customer":"B","theaterId":"43"}])
        );
        drop(team);
        let mut team = Team::open(&path, true)?;
        assert_eq!(team.handle("b".into(), cmd.clone()), reply);
        let mut other = cmd;
        other["name"] = json!("Ben");
        other["ffa"] = json!(3456);
        assert!(team.handle("b".into(), other)["error"].is_string());
        assert_eq!(team.handle("b".into(), save())["conflict"], true);
        let mut clear = save();
        clear["action"] = json!("clear");
        clear["revision"] = json!(1);
        clear["ffa"] = Value::Null;
        let reply = team.handle("b".into(), clear);
        assert_eq!(reply["event"]["previousFfa"], 1234);
        let all = team.dashboard(0)?;
        assert_eq!(all["cursor"], 2);
        assert_eq!(all["events"][1]["action"], "clear");
        assert_eq!(team.dashboard(1)?["events"].as_array().unwrap().len(), 1);
        team.db
            .execute("UPDATE records SET group_id=2 WHERE customer='B'", [])?;
        assert_eq!(team.dashboard(0)?["events"][0]["targets"], json!([]));
        Ok(())
    }

    #[test]
    fn clients_change_customer_disconnect_and_expire() -> Result<()> {
        let dir = directory()?;
        let mut team = Team::open(&dir.0.join("test.sqlite"), true)?;
        for (id, customer) in [("a", "A"), ("b", "B"), ("a", "C")] {
            team.handle(
                id.into(),
                json!({"type":"poll","name":id,"customer":customer,"after":0}),
            );
        }
        let status = team.dashboard(0)?;
        assert_eq!(status["clients"].as_array().unwrap().len(), 2);
        assert_eq!(status["clients"][0]["customer"], "C");
        team.handle("b".into(), json!({"type":"disconnect"}));
        team.clients.get_mut("a").unwrap().seen -= Duration::from_secs(31);
        assert_eq!(team.dashboard(0)?["clients"], json!([]));
        Ok(())
    }

    #[test]
    fn unlinked_records_never_inherit_by_customer_id() -> Result<()> {
        let dir = directory()?;
        let mut team = Team::open(&dir.0.join("test.sqlite"), true)?;
        let mut cmd = save();
        cmd["customer"] = json!("C");
        assert_eq!(team.handle("c".into(), cmd)["event"]["targets"], json!([]));
        let mut cmd = save();
        cmd["theaterId"] = json!("missing");
        assert!(team.handle("c".into(), cmd)["error"].is_string());
        assert_eq!(team.dashboard(0)?["cursor"], 1);
        Ok(())
    }
}

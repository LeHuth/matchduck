//! Manual corrections change membership only. Source records remain intact.
use super::*;

struct Link {
    uuid: String,
    group: i64,
    reference: Option<i64>,
    manual: bool,
}

impl Link {
    fn read(db: &Connection, id: &Value) -> Result<Self> {
        let uuid = id.as_str().ok_or("Expected a cinema UUID")?;
        let mut query = db.prepare(
            "SELECT group_id,reference_ffa,manual FROM cinemas JOIN match_groups ON uuid=cinema_uuid
             WHERE uuid=? AND retired=0",
        )?;
        let mut links = query.query([uuid])?;
        let row = links.next()?.ok_or("Cinema is missing or inactive")?;
        let link = Self {
            uuid: uuid.to_owned(),
            group: row.get(0)?,
            reference: row.get(1)?,
            manual: row.get(2)?,
        };
        if links.next()?.is_some() {
            return Err("Cinema has more than one group".into());
        }
        Ok(link)
    }

    fn snapshot(&self) -> Value {
        json!({"uuid":self.uuid,"group":self.group,"reference":self.reference,"manual":self.manual})
    }
}

fn merge(db: &Connection, source: &Link, target: &Link) -> Result<Value> {
    if source.uuid == target.uuid {
        return Err("Choose two different cinemas".into());
    }
    let incompatible: bool = db.query_row(
        "SELECT count(customer)>count(DISTINCT customer)
         FROM records WHERE group_id IN (?,?)",
        [source.group, target.group],
        |row| row.get(0),
    )?;
    if incompatible {
        return Err("Resolve duplicate customer records first".into());
    }
    let moved = db
        .prepare("SELECT rowid FROM records WHERE group_id=? ORDER BY rowid")?
        .query_map([source.group], |row| row.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if moved.is_empty() {
        return Err("Source has no records".into());
    }
    db.execute(
        "UPDATE records SET group_id=? WHERE group_id=?",
        [target.group, source.group],
    )?;
    db.execute("DELETE FROM match_groups WHERE group_id=?", [source.group])?;
    db.execute(
        "UPDATE cinemas SET retired=1,manual=1,reference_ffa=NULL WHERE uuid=?",
        [&source.uuid],
    )?;
    db.execute(
        "UPDATE cinemas SET manual=1,reference_ffa=(SELECT approved FROM reference_state WHERE group_id=?) WHERE uuid=?",
        params![target.group, target.uuid],
    )?;
    Ok(
        json!({"before":[source.snapshot(),target.snapshot()],"source":source.uuid,"target":target.uuid,"rows":moved,"created":[]}),
    )
}

fn separate(db: &Connection, source: &Link, rows: &Value, split: bool) -> Result<Value> {
    let ids = rows
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or("Select at least one record")?;
    let count: i64 = db.query_row(
        "SELECT count(*) FROM records WHERE group_id=?",
        [source.group],
        |row| row.get(0),
    )?;
    let mut created = Vec::new();
    let mut target = None;
    let mut moved_reference = false;
    for id in ids {
        let id = id.as_i64().ok_or("Expected integer record IDs")?;
        let reference: bool = db
            .query_row(
                "SELECT customer IS NULL FROM records WHERE group_id=? AND rowid=?",
                [source.group, id],
                |row| row.get(0),
            )
            .map_err(|e| {
                if matches!(e, rusqlite::Error::QueryReturnedNoRows) {
                    "Record is repeated or outside the selected cinema".to_owned()
                } else {
                    e.to_string()
                }
            })?;
        if reference && !split {
            return Err("Reference records cannot be unlinked".into());
        }
        moved_reference |= reference;
        if created.is_empty() || !split {
            let state = if split {
                let uuid = Uuid::new_v4().to_string();
                db.execute("INSERT INTO cinemas(uuid,manual) VALUES (?,1)", [&uuid])?;
                target = Some(uuid);
                "linked"
            } else {
                "manually unlinked"
            };
            db.execute(
                "INSERT INTO match_groups(state,cinema_uuid) VALUES (?,?)",
                params![state, target],
            )?;
            created.push(db.last_insert_rowid());
        }
        db.execute(
            "UPDATE records SET group_id=? WHERE rowid=?",
            params![created.last(), id],
        )?;
    }
    if ids.len() as i64 >= count {
        return Err("Leave at least one record on the original cinema".into());
    }
    if moved_reference {
        db.execute(
            "UPDATE cinemas SET reference_ffa=NULL WHERE uuid=?",
            [&source.uuid],
        )?;
        db.execute("UPDATE cinemas SET reference_ffa=(SELECT approved FROM reference_state JOIN match_groups USING(group_id) WHERE cinema_uuid=uuid) WHERE uuid IN (?,?)",params![source.uuid,target])?;
    }
    db.execute("UPDATE cinemas SET manual=1 WHERE uuid=?", [&source.uuid])?;
    Ok(
        json!({"before":[source.snapshot()],"source":source.uuid,"target":target,"rows":ids,"created":created}),
    )
}

fn establish(db: &Connection, rows: &Value) -> Result<Value> {
    let ids = rows
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or("Select records from one review group")?;
    let (original,state):(i64,String)=db.query_row(
        "SELECT group_id,state FROM records r JOIN match_groups USING(group_id) WHERE r.rowid=? AND cinema_uuid IS NULL",
        [ids[0].as_i64()],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let uuid = Uuid::new_v4().to_string();
    db.execute("INSERT INTO cinemas(uuid,manual) VALUES (?,1)", [&uuid])?;
    db.execute(
        "INSERT INTO match_groups(state,cinema_uuid) VALUES ('linked',?)",
        [&uuid],
    )?;
    let group = db.last_insert_rowid();
    for id in ids {
        if db.execute(
            "UPDATE records SET group_id=? WHERE group_id=? AND rowid=?",
            params![group, original, id.as_i64()],
        )? != 1
        {
            return Err("Select distinct records within a single review group".into());
        }
    }
    let (invalid, reference): (bool, Option<i64>) = db.query_row(
        "SELECT count(customer)>count(DISTINCT customer),
        (SELECT approved FROM reference_state WHERE group_id=?1)
        FROM records WHERE group_id=?1",
        [group],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if invalid {
        return Err("Resolve duplicate customers first".into());
    }
    db.execute(
        "UPDATE cinemas SET reference_ffa=? WHERE uuid=?",
        params![reference, uuid],
    )?;
    let removed=db.execute("DELETE FROM match_groups WHERE group_id=? AND NOT EXISTS(SELECT 1 FROM records WHERE group_id=?)",[original,original])?==1;
    Ok(
        json!({"before":[],"original":original,"state":state,"removed":removed,"target":uuid,"rows":ids,"created":[group]}),
    )
}

// An import may replace all record rowids. Never replay a correction across that boundary.
fn undo(db: &Connection) -> Result<Value> {
    let mut history = db.prepare("SELECT id, action, details FROM audit ORDER BY id DESC")?;
    let mut entries = history.query([])?;
    let mut skip = 0;
    while let Some(row) = entries.next()? {
        let action: String = row.get(1)?;
        match action.as_str() {
            "undo" => {
                skip += 1;
                continue;
            }
            "regroup" | "reference" | "establish" | "merge" | "split" | "unlink" => {}
            _ => break,
        }
        if skip > 0 {
            skip -= 1;
            continue;
        }
        let revision: i64 = row.get(0)?;
        let data: Value = serde_json::from_str(&row.get::<_, String>(2)?)?;
        if action == "regroup" {
            super::regroup::undo(db, &data)?;
            return Ok(json!({"undone":revision}));
        }
        if action == "reference" {
            db.execute(
                "DELETE FROM reference_choices WHERE uuid=?",
                [data["source"].as_str()],
            )?;
            return Ok(json!({"undone":revision}));
        }
        let group = data["original"]
            .as_i64()
            .or_else(|| data["before"][0]["group"].as_i64())
            .ok_or("Invalid correction history")?;
        if data["removed"] == true {
            db.execute(
                "INSERT INTO match_groups(group_id,state) VALUES (?,?)",
                params![group, data["state"].as_str()],
            )?;
        }
        if action == "merge" {
            db.execute(
                "INSERT INTO match_groups(group_id,state,cinema_uuid) VALUES (?,'linked',?)",
                params![group, data["source"].as_str()],
            )?;
            db.execute(
                "UPDATE cinemas SET reference_ffa=NULL WHERE uuid=?",
                [data["target"].as_str()],
            )?;
        }
        for id in data["rows"].as_array().ok_or("Missing record IDs")? {
            if db.execute(
                "UPDATE records SET group_id=? WHERE rowid=?",
                params![group, id.as_i64()],
            )? != 1
            {
                return Err("Record has disappeared since the correction".into());
            }
        }
        for created in data["created"].as_array().ok_or("Missing group IDs")? {
            db.execute(
                "DELETE FROM match_groups WHERE group_id=?",
                [created.as_i64()],
            )?;
        }
        if action == "split" || action == "establish" {
            db.execute(
                "UPDATE cinemas SET retired=1,reference_ffa=NULL WHERE uuid=?",
                [data["target"].as_str()],
            )?;
        }
        for link in data["before"].as_array().ok_or("Missing cinema history")? {
            db.execute(
                "UPDATE cinemas SET retired=0,reference_ffa=?,manual=? WHERE uuid=?",
                params![
                    link["reference"].as_i64(),
                    link["manual"].as_bool(),
                    link["uuid"].as_str()
                ],
            )?;
        }
        return Ok(json!({"undone":revision,"source":data["source"],"target":data["target"]}));
    }
    Err("No correction to undo since the last import".into())
}

pub(super) fn apply(db: &mut Connection, request: &Value) -> Result<Value> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    // A concurrent import may have committed between the HTTP revision check and this lock.
    if let Some(expected) = request.get("revision") {
        let actual: i64 = tx.query_row("SELECT coalesce(max(id),0) FROM audit", [], |row| {
            row.get(0)
        })?;
        if expected.as_i64() != Some(actual) {
            return Err("Directory changed. Refresh before editing.".into());
        }
    }
    let action = request["action"].as_str().ok_or("Missing action")?;
    let data = if action == "undo" {
        undo(&tx)?
    } else if action == "establish" {
        establish(&tx, &request["rows"])?
    } else {
        let source = Link::read(&tx, &request["source"])?;
        match action {
            "reference" => {
                let ffa = request["ffa"].as_i64().ok_or("Select a reference number")?;
                if !matches!(ffa,1000..=9999|1000000..=9999999) {
                    return Err("Invalid reference number".into());
                }
                let n=tx.execute("INSERT INTO reference_choices(uuid,evidence,ffa)
                    SELECT ?1,e.signature,?2 FROM reference_evidence e JOIN reference_state s USING(group_id)
                    WHERE e.group_id=?3 AND s.approved IS NULL
                    AND EXISTS(SELECT 1 FROM records WHERE customer IS NULL AND group_id=?3 AND ffa=?2)
                    AND NOT EXISTS(SELECT 1 FROM records WHERE customer IS NULL AND group_id<>?3 AND ffa=?2)
                    ON CONFLICT(uuid) DO UPDATE SET evidence=excluded.evidence,ffa=excluded.ffa",
                    params![source.uuid,ffa,source.group])?;
                if n != 1 {
                    return Err(
                        "Choose an unresolved reference number unique to this cinema".into(),
                    );
                }
                json!({"source":source.uuid,"ffa":ffa,"actor":request["name"]})
            }
            "merge" => merge(&tx, &source, &Link::read(&tx, &request["target"])?)?,
            "split" | "unlink" => separate(&tx, &source, &request["rows"], action == "split")?,
            _ => return Err("Unknown correction".into()),
        }
    };
    tx.execute(
        "INSERT INTO audit(action,details) VALUES (?,?)",
        params![action, data.to_string()],
    )?;
    let revision = tx.last_insert_rowid();
    tx.commit()?;
    Ok(json!({"action":action,"source":data["source"],"target":data["target"],"revision":revision}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn db() -> Result<Connection> {
        let db = Connection::open_in_memory()?;
        db.execute_batch("PRAGMA foreign_keys=ON;")?;
        db.execute_batch(include_str!("schema.sql"))?;
        db.execute_batch(include_str!("migration.sql"))?;
        db.execute_batch(include_str!("reference.sql"))?;
        db.execute_batch("INSERT INTO cinemas(uuid,reference_ffa) VALUES ('a',1234),('b',NULL);
        INSERT INTO match_groups VALUES (1,'linked','a'),(2,'linked','b'),(3,'unlinked',NULL);
        INSERT INTO records VALUES (1,NULL,NULL,1234,'reference','single','{}'),(1,'X','1',1234,'customer','hasNumber','{}'),(2,'Y','1',NULL,'','none','{}'),(3,'Z','1',NULL,'','none','{}');")?;
        Ok(db)
    }

    fn scalar(db: &Connection, sql: &str) -> i64 {
        db.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn merge_split_then_undo_restores_reference_and_ids() -> Result<()> {
        let mut db = db()?;
        apply(
            &mut db,
            &json!({"action":"merge","source":"a","target":"b"}),
        )?;
        assert_eq!(
            scalar(&db, "SELECT reference_ffa FROM cinemas WHERE uuid='b'"),
            1234
        );
        apply(&mut db, &json!({"action":"split","source":"b","rows":[1]}))?;
        assert_eq!(
            scalar(&db, "SELECT id FROM cinemas WHERE reference_ffa=1234"),
            3
        );
        for _ in 0..2 {
            apply(&mut db, &json!({"action":"undo"}))?;
        }
        assert_eq!(
            scalar(&db, "SELECT id FROM cinemas WHERE reference_ffa=1234"),
            1
        );
        assert_eq!(
            scalar(
                &db,
                "SELECT count(*) FROM cinemas WHERE retired=0 AND manual=0"
            ),
            2
        );
        assert!(apply(&mut db, &json!({"action":"undo"})).is_err());
        Ok(())
    }

    #[test]
    fn invalid_membership_rolls_back() -> Result<()> {
        let mut db = db()?;
        assert!(
            apply(
                &mut db,
                &json!({"action":"split","source":"a","rows":[2],"revision":9})
            )
            .is_err()
        );
        for rows in [json!([2, 2]), json!([2, 3]), json!([2, 1]), json!([])] {
            assert!(apply(&mut db, &json!({"action":"split","source":"a","rows":rows})).is_err());
        }
        db.execute(
            "UPDATE records SET customer='X',theater_id='2' WHERE customer='Y'",
            [],
        )?;
        assert!(
            apply(
                &mut db,
                &json!({"action":"merge","source":"a","target":"b"})
            )
            .is_err()
        );
        assert_eq!(scalar(&db, "SELECT count(*) FROM audit"), 0);
        assert_eq!(scalar(&db, "SELECT count(*) FROM cinemas"), 2);
        assert_eq!(
            scalar(&db, "SELECT count(*) FROM records WHERE group_id=1"),
            2
        );
        Ok(())
    }

    #[test]
    fn unlink_and_establish_are_reversible_until_import() -> Result<()> {
        let mut db = db()?;
        apply(&mut db, &json!({"action":"unlink","source":"a","rows":[2]}))?;
        assert_eq!(scalar(&db, "SELECT count(*) FROM directory"), 2);
        apply(&mut db, &json!({"action":"establish","rows":[2]}))?;
        assert_eq!(scalar(&db, "SELECT count(*) FROM directory"), 3);
        apply(&mut db, &json!({"action":"undo"}))?;
        assert_eq!(scalar(&db, "SELECT count(*) FROM directory"), 2);
        apply(&mut db, &json!({"action":"undo"}))?;
        assert_eq!(scalar(&db, "SELECT count(*) FROM directory"), 3);
        apply(&mut db, &json!({"action":"establish","rows":[4]}))?;
        db.execute(
            "INSERT INTO audit(action,details) VALUES ('import','{}')",
            [],
        )?;
        assert!(apply(&mut db, &json!({"action":"undo"})).is_err());
        Ok(())
    }
}

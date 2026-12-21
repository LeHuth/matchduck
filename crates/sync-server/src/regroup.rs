//! Re-evaluate unresolved components in place. Removing FFA edges can only
//! split a component. Keep record rowids, locked identities and evidence intact.
use super::*;

pub(super) fn run(db: &mut Connection) -> Result<()> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    // A previous import may have retired an identity for these keys.
    // Leave reconciliation to review, just as a full refresh would.
    let mut anchors = BTreeSet::new();
    if tx.table_exists(None, "record_history")? {
        let mut history = tx.prepare(
            "SELECT DISTINCT record_key FROM record_history WHERE cinema_uuid IS NOT NULL",
        )?;
        for key in history.query_map([], |r| r.get::<_, String>(0))? {
            anchors.insert(key?);
        }
    }
    let mut changes = vec![];
    let mut linked = 0;
    let pending = tx.prepare("SELECT group_id,state FROM match_groups WHERE cinema_uuid IS NULL
        AND state IN ('conflicting numbers','inconsistent venue','restricted evidence','multiple records at one customer')
        ORDER BY group_id")?.query_map([], |r| Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (original, state) in pending {
        let mut ids = vec![];
        let mut records = vec![];
        let mut query = tx
            .prepare_cached("SELECT rowid,evidence FROM records WHERE group_id=? ORDER BY rowid")?;
        let mut rows = query.query([original])?;
        while let Some(row) = rows.next()? {
            ids.push(row.get::<_, i64>(0)?);
            records.push(Record::new(serde_json::from_str(
                &row.get::<_, String>(1)?,
            )?));
        }
        let mut plans = groups(&records);
        for (members, next) in &mut plans {
            if *next != "linked" {
                continue;
            }
            for &i in members.iter() {
                let r = &records[i];
                if anchors.contains(&incremental::key(r)) {
                    *next = "identity review";
                    break;
                }
                if r.customer.is_none()
                    && let Some(n) = r.ffa
                {
                    if tx.query_row("SELECT EXISTS(SELECT 1 FROM records WHERE customer IS NULL AND ffa=? AND group_id<>?)",params![n,original], |row| row.get::<_,bool>(0))? {
                        *next = "shared reference number";
                        break;
                    }
                    if tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM cinemas WHERE reference_ffa=?)",
                        [n],
                        |row| row.get::<_, bool>(0),
                    )? {
                        *next = "identity review";
                        break;
                    }
                }
            }
        }
        if plans.is_empty() || (plans.len() == 1 && plans[0].1 == state) {
            continue;
        }
        let mut created = vec![];
        let mut extra = vec![];
        for (index, (members, next)) in plans.into_iter().enumerate() {
            let uuid = if next == "linked" {
                let id = Uuid::new_v4().to_string();
                let number = members
                    .iter()
                    .map(|&i| &records[i])
                    .find(|r| r.customer.is_none())
                    .and_then(|r| r.ffa);
                tx.execute(
                    "INSERT INTO cinemas(uuid,reference_ffa) VALUES (?,?)",
                    params![id, number],
                )?;
                created.push(id.clone());
                linked += 1;
                Some(id)
            } else {
                None
            };
            if index == 0 {
                tx.execute(
                    "UPDATE match_groups SET state=?,cinema_uuid=? WHERE group_id=?",
                    params![next, uuid, original],
                )?;
            } else {
                tx.execute(
                    "INSERT INTO match_groups(state,cinema_uuid) VALUES (?,?)",
                    params![next, uuid],
                )?;
                let group = tx.last_insert_rowid();
                extra.push(group);
                for i in members {
                    tx.execute(
                        "UPDATE records SET group_id=? WHERE rowid=?",
                        params![group, ids[i]],
                    )?;
                }
            }
        }
        changes.push(json!({"original":original,"state":state,"extra":extra,"created":created}));
    }
    if !changes.is_empty() {
        tx.execute(
            "INSERT INTO audit(action,details) VALUES ('regroup',?)",
            [json!({"changes":changes,"linked":linked}).to_string()],
        )?;
    }
    tx.commit()?;
    println!(
        "{} original groups changed, {linked} identities created",
        changes.len()
    );
    Ok(())
}

pub(super) fn undo(db: &Connection, data: &Value) -> Result<()> {
    for change in data["changes"]
        .as_array()
        .ok_or("Missing regroup history")?
    {
        let original = change["original"].as_i64().ok_or("Missing group")?;
        db.execute(
            "UPDATE match_groups SET state=?,cinema_uuid=NULL WHERE group_id=?",
            params![change["state"].as_str(), original],
        )?;
        for group in change["extra"]
            .as_array()
            .ok_or("Missing subgroup history")?
        {
            db.execute(
                "UPDATE records SET group_id=? WHERE group_id=?",
                params![original, group.as_i64()],
            )?;
            db.execute(
                "DELETE FROM match_groups WHERE group_id=?",
                [group.as_i64()],
            )?;
        }
        for uuid in change["created"]
            .as_array()
            .ok_or("Missing identity history")?
        {
            db.execute(
                "UPDATE cinemas SET retired=1,reference_ffa=NULL WHERE uuid=?",
                [uuid.as_str()],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_towns_keep_customer_numbers_and_undo_batch() -> Result<()> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch("PRAGMA foreign_keys=ON")?;
        let rows = [
            Record::new(
                json!({"name":"Open Air Kino Oelde","street":"Goldbrink 4","city":"Oelde","postal_code":"59302","number":1002878,"origin":"reference","status":"single"}),
            ),
            Record::new(
                json!({"name":"Mondlichtspiele","street":"Breuelweg 5","city":"Warendorf","postal_code":"48231","number":2878,"customer":"A","theater_id":"1","origin":"customer","status":"hasNumber"}),
            ),
            Record::new(
                json!({"name":"Mondlichtspiele","street":"Breuelweg 5","city":"Warendorf","postal_code":"48231","number":1002878,"customer":"B","theater_id":"2","origin":"customer","status":"differs"}),
            ),
        ];
        assert_eq!(
            groups(&rows),
            vec![(vec![0], "linked"), (vec![1, 2], "linked")]
        );
        build(&mut db, &[], &[])?;
        db.execute_batch("INSERT INTO match_groups VALUES (55,'conflicting numbers',NULL)")?;
        for r in &rows {
            db.execute(
                "INSERT INTO records VALUES (55,?,?,?,?,?,?)",
                params![
                    r.customer,
                    r.id,
                    r.ffa,
                    r.origin,
                    r.status,
                    r.details.to_string()
                ],
            )?;
        }
        run(&mut db)?;
        run(&mut db)?;
        let count = |sql: &str| db.query_row(sql, [], |r| r.get::<_, i64>(0));
        assert_eq!(count("SELECT count(*) FROM audit")?, 1);
        assert_eq!(count("SELECT count(*) FROM shared_cinemas")?, 1);
        assert_eq!(
            count(
                "SELECT count(*) FROM directory WHERE customer IS NOT NULL AND reference_ffa IS NULL"
            )?,
            2
        );
        assert_eq!(count("SELECT count(DISTINCT ffa) FROM records")?, 2);
        identity::apply(&mut db, &json!({"action":"undo"}))?;
        assert_eq!(db.query_row("SELECT count(*) FROM records JOIN match_groups USING(group_id) WHERE group_id=55 AND state='conflicting numbers' AND cinema_uuid IS NULL",[],|r|r.get::<_,i64>(0))?,3);
        Ok(())
    }

    #[test]
    fn mixed_formats_and_reused_references_never_authorize_suggestions() -> Result<()> {
        let reference = |name: &str, street: &str, n: i64| {
            Record::new(
                json!({"name":name,"street":street,"city":"Berlin","postal_code":"10115","number":n,"origin":"reference","status":"single"}),
            )
        };
        let a = reference("Gloria", "Markt 12", 1004321);
        let b = reference("Apollo", "Allee 5", 1004321);
        let other = reference("Gloria", "Markt 12", 1234);
        let customer = Record::new(
            json!({"name":"Gloria","street":"Markt 12","city":"Berlin","postal_code":"10115","number":4321,"customer":"A"}),
        );
        assert_eq!(classify(&[&a, &customer]), "inconsistent venue");
        assert_eq!(classify(&[&a, &other]), "conflicting numbers");
        let mut db = Connection::open_in_memory()?;
        build(&mut db, &[a, b], &[])?;
        assert_eq!(db.query_row("SELECT count(*) FROM match_groups WHERE state='shared reference number' AND cinema_uuid IS NULL",[],|r|r.get::<_,i64>(0))?,2);
        Ok(())
    }
}

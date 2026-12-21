//! Reconcile a complete incoming snapshot with the existing directory.
//! Group numbers are temporary. Only a cinema UUID survives between snapshots.
use super::*;

pub(super) fn key(r: &Record) -> String {
    match &r.customer {
        Some(c) => json!(["customer", c.to_lowercase(), r.id]),
        None if !string(&r.details["source_id"]).is_empty() => {
            json!(["source", r.details["source"], r.details["source_id"]])
        }
        None => json!([
            "reference",
            r.details["source"],
            r.ffa,
            r.details["name"],
            r.details["street"],
            r.details["city"]
        ]),
    }
    .to_string()
}

fn stable(r: &Record) -> Value {
    let mut v = r.details.clone();
    for field in ["loaded_at", "ran_at", "source_table"] {
        v.as_object_mut().unwrap().remove(field);
    }
    v
}

pub(super) fn update(db: &mut Connection, rows: &[Record], reports: &[Value]) -> Result<()> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let customers: BTreeSet<_> = rows
        .iter()
        .filter_map(|r| r.customer.as_ref().map(|s| s.to_lowercase()))
        .collect();
    let mut manual: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut prior = BTreeMap::new();
    let mut memberships: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut references = false;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS record_history (
 revision INTEGER, group_id INTEGER, state TEXT, cinema_uuid TEXT, record_key TEXT, evidence TEXT);
 CREATE INDEX IF NOT EXISTS record_history_revision ON record_history(revision);",
    )?;
    tx.execute(
        "INSERT INTO audit(action,details) VALUES ('import',?)",
        [json!({"customers":customers,"records":rows.len()}).to_string()],
    )?;
    let revision = tx.last_insert_rowid();
    {
        let mut old = tx.prepare(
            "SELECT r.group_id,g.state,g.cinema_uuid,(coalesce(c.manual,0) OR g.state='manually unlinked'),r.evidence
 FROM records r JOIN match_groups g USING(group_id) LEFT JOIN cinemas c ON g.cinema_uuid=c.uuid",
        )?;
        let mut archive = tx.prepare("INSERT INTO record_history VALUES (?,?,?,?,?,?)")?;
        let mut cursor = old.query([])?;
        while let Some(row) = cursor.next()? {
            let raw: String = row.get(4)?;
            let r = Record::new(serde_json::from_str(&raw)?);
            if let Some(name) = &r.customer {
                if !customers.contains(&name.to_lowercase()) {
                    return Err(format!("Missing customer {name} in update").into());
                }
            } else {
                references = true;
            }
            let k = key(&r);
            let uuid: Option<String> = row.get(2)?;
            if row.get::<_, bool>(3)? {
                manual.entry(k.clone()).or_default().push(stable(&r));
            }
            if let Some(id) = &uuid {
                memberships
                    .entry(id.clone())
                    .or_default()
                    .push(stable(&r).to_string());
                prior.insert(k.clone(), r);
            }
            archive.execute(params![
                revision,
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                uuid,
                k,
                raw
            ])?;
        }
    }
    if references && !rows.iter().any(|r| r.customer.is_none()) {
        return Err("Missing reference records".into());
    }

    // Manual corrections stay authoritative. Require explicit reconciliation if
    // their underlying rows changed or disappeared. Ignore run timestamps.
    let mut incoming = vec![];
    for r in rows {
        if let Some(v) = manual.get_mut(&key(r)) {
            let pos = v
                .iter()
                .position(|old| *old == stable(r))
                .ok_or_else(|| format!("Review changed manual record {} before update", key(r)))?;
            v.swap_remove(pos);
        } else {
            incoming.push(Record::new(r.details.clone()));
        }
    }
    if let Some((k, _)) = manual.iter().find(|(_, v)| !v.is_empty()) {
        return Err(format!("Review removed manual record {k} before update").into());
    }

    // Keep anchors across temporary absences. A dangling, retired anchor cannot
    // silently create another cinema or resurrect a superseded identity.
    let mut anchors: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut numbers = BTreeMap::new();
    let mut available = BTreeSet::new();
    {
        let mut q=tx.prepare("SELECT DISTINCT record_key,cinema_uuid FROM record_history WHERE cinema_uuid IS NOT NULL")?;
        for pair in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (k, id) = pair?;
            anchors.entry(k).or_default().insert(id);
        }
        let mut q = tx.prepare("SELECT uuid,reference_ffa,manual,retired FROM cinemas")?;
        let mut cursor = q.query([])?;
        while let Some(row) = cursor.next()? {
            let id: String = row.get(0)?;
            if let Some(n) = row.get::<_, Option<i64>>(1)? {
                numbers.insert(n, id.clone());
            }
            if !row.get::<_, bool>(2)? && !row.get::<_, bool>(3)? {
                available.insert(id);
            }
        }
    }
    let plans = groups(&incoming);
    let mut candidates = vec![];
    let mut counts = BTreeMap::new();
    for (indices, _) in &plans {
        let mut ids = BTreeSet::new();
        for &i in indices {
            let r = &incoming[i];
            if let Some(existing) = anchors.get(&key(r)) {
                ids.extend(existing.iter().cloned());
            }
            if r.customer.is_none()
                && let Some(id) = r.ffa.and_then(|n| numbers.get(&n))
            {
                ids.insert(id.clone());
            }
        }
        for id in &ids {
            *counts.entry(id.clone()).or_insert(0) += 1;
        }
        candidates.push(ids);
    }
    tx.execute_batch("DELETE FROM records WHERE group_id IN (SELECT group_id FROM match_groups WHERE (cinema_uuid IS NULL AND state<>'manually unlinked') OR cinema_uuid IN (SELECT uuid FROM cinemas WHERE manual=0));
 DELETE FROM match_groups WHERE (cinema_uuid IS NULL AND state<>'manually unlinked') OR cinema_uuid IN (SELECT uuid FROM cinemas WHERE manual=0);
 UPDATE cinemas SET retired=1 WHERE manual=0;")?;
    let start: i64 = tx.query_row(
        "SELECT coalesce(max(group_id),-1)+1 FROM match_groups",
        [],
        |r| r.get(0),
    )?;
    for (offset, ((indices, mut state), ids)) in plans.into_iter().zip(candidates).enumerate() {
        let gid = start + i64::try_from(offset)?;
        let mut uuid = None;
        // Preserve existing IDs when tighter address rules would flag an
        // otherwise identical snapshot. Any new/changed evidence must qualify.
        if state == "inconsistent venue"
            && ids.len() == 1
            && let Some(previous) = memberships.get_mut(ids.first().unwrap())
            && previous.len() == indices.len()
        {
            let mut current: Vec<_> = indices
                .iter()
                .map(|&i| stable(&incoming[i]).to_string())
                .collect();
            current.sort_unstable();
            previous.sort_unstable();
            if current == *previous {
                state = "linked";
            }
        }
        if state == "linked" {
            let number = indices
                .iter()
                .map(|&i| &incoming[i])
                .find(|r| r.customer.is_none())
                .and_then(|r| r.ffa);
            if ids.is_empty() {
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO cinemas(uuid,reference_ffa) VALUES (?,?)",
                    params![id, number],
                )?;
                uuid = Some(id);
            } else {
                let id = ids.first().unwrap();
                let unchanged = indices.iter().any(|&i| {
                    let r = &incoming[i];
                    prior.get(&key(r)).is_some_and(|p| {
                        stable(p) == stable(r) || compare(&r.key, &p.key).verdict == Verdict::Same
                    })
                });
                if ids.len() == 1 && counts[id] == 1 && available.contains(id) && unchanged {
                    tx.execute(
                        "UPDATE cinemas SET retired=0,reference_ffa=? WHERE uuid=?",
                        params![number, id],
                    )?;
                    uuid = Some(id.clone());
                } else {
                    state = "identity review";
                }
            }
        }
        tx.execute(
            "INSERT INTO match_groups VALUES (?,?,?)",
            params![gid, state, uuid],
        )?;
        for i in indices {
            let r = &incoming[i];
            tx.execute(
                "INSERT INTO records VALUES (?,?,?,?,?,?,?)",
                params![
                    gid,
                    r.customer,
                    r.customer.as_ref().map(|_| &r.id),
                    r.ffa,
                    r.origin,
                    r.status,
                    r.details.to_string()
                ],
            )?;
        }
    }
    for report in reports {
        tx.execute("INSERT INTO imports VALUES (?)", [report.to_string()])?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(name: &str, num: i64) -> Record {
        Record::new(
            json!({"customer":name,"theater_id":"1","name":"Gloria","street":"Markt 12","city":"Berlin","postal_code":"10115","number":num,"origin":"customer"}),
        )
    }
    fn fixture() -> Result<(Connection, Vec<Record>)> {
        let mut db = Connection::open_in_memory()?;
        let rows = vec![sample("A", 1234), sample("B", 1234)];
        build(&mut db, &rows, &[])?;
        Ok((db, rows))
    }
    fn ids(db: &Connection) -> rusqlite::Result<(i64, String)> {
        db.query_row("SELECT id,uuid FROM cinemas WHERE retired=0", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
    }
    #[test]
    fn refresh_preserves_ids_and_archives_prior_records() -> Result<()> {
        let (mut db, mut rows) = fixture()?;
        let old = ids(&db)?;
        rows.reverse();
        rows.push(sample("C", 1234));
        update(&mut db, &rows, &[])?;
        assert_eq!(ids(&db)?, old);
        assert_eq!(
            db.query_row("SELECT count(*) FROM record_history", [], |r| r
                .get::<_, i64>(0))?,
            2
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM directory", [], |r| r.get::<_, i64>(0))?,
            3
        );
        Ok(())
    }
    #[test]
    fn missing_customer_rolls_back() -> Result<()> {
        let (mut db, rows) = fixture()?;
        let old = ids(&db)?;
        assert!(update(&mut db, &rows[..1], &[]).is_err());
        assert_eq!(ids(&db)?, old);
        Ok(())
    }
    #[test]
    fn manual_links_and_unlinks_survive_refresh() -> Result<()> {
        let (mut db, mut rows) = fixture()?;
        db.execute_batch("UPDATE cinemas SET manual=1; INSERT INTO match_groups VALUES (100,'manually unlinked',NULL);UPDATE records SET group_id=100 WHERE customer='B'")?;
        update(&mut db, &rows, &[])?;
        assert_eq!(
            db.query_row("SELECT group_id FROM records WHERE customer='B'", [], |r| r
                .get::<_, i64>(0))?,
            100
        );
        rows[0] = sample("A", 6789);
        assert!(update(&mut db, &rows, &[]).is_err());
        Ok(())
    }
    #[test]
    fn changed_customer_number_preserves_identity() -> Result<()> {
        let (mut db, mut rows) = fixture()?;
        let old = ids(&db)?;
        rows[1] = sample("B", 4321);
        update(&mut db, &rows, &[])?;
        assert_eq!(ids(&db)?, old);
        assert_eq!(
            db.query_row("SELECT count(*) FROM directory", [], |r| r.get::<_, i64>(0))?,
            2
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM suggestions", [], |r| r
                .get::<_, i64>(0))?,
            0
        );
        Ok(())
    }
}

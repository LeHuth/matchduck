//! Initialize, refresh and administer a shared cinema directory. Never open the desktop data directory.
mod admin;
mod identity;
mod incremental;
mod regroup;
mod team;
use address_match::{Place, PlaceKey, Verdict, compare};
use matchduck_core::Session;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Result<Self> {
        let dir = env::temp_dir().join(format!("matchduck-{}", Uuid::new_v4()));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&dir)?;
        Ok(Self(dir))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Record {
    customer: Option<String>,
    id: String,
    key: PlaceKey,
    ffa: Option<i64>,
    origin: String,
    status: String,
    details: Value,
}
fn string(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
impl Record {
    fn new(v: Value) -> Self {
        let key = PlaceKey::new(&Place {
            name: &string(&v["name"]),
            street: &string(&v["street"]),
            postal_code: &string(&v["postal_code"]),
            city: &string(&v["city"]),
        });
        Self {
            customer: v["customer"].as_str().map(str::to_owned),
            id: string(&v["theater_id"]),
            key,
            ffa: v["number"].as_i64(),
            origin: string(&v["origin"]),
            status: string(&v["status"]),
            details: v,
        }
    }
    fn blocked(&self) -> bool {
        self.details["import_review"] == true
            || matches!(self.status.as_str(), "disputed" | "closed")
            || self.origin == "assistant"
            || matches!(
                self.details["decision"].as_str(),
                Some("reject" | "suggest")
            )
            || self
                .ffa
                .is_some_and(|n| !matches!(n,1000..=9999|1000000..=9999999))
    }
}

const REFERENCE: &str = "SELECT r.*, r.ffa_nr AS number, v.status, 'reference' AS origin
 FROM matchduck_reference r JOIN ffa_reference v USING(ffa_nr)
 ORDER BY r.ffa_nr,r.source,r.source_id,r.name,r.street,r.postal_code,r.city";
const CUSTOMER: &str = "SELECT f.*,coalesce(f.current_ffa,r.ffa_nr) AS number,
 CASE WHEN f.current_ffa IS NOT NULL THEN 'customer' ELSE r.origin END AS origin,
 d.kind AS decision,d.decided_by,d.note,d.confirmed,d.decided_at,d.ffa_nr AS decision_number,
 a.verdict AS assessment,a.note AS assessment_note,a.decided_by AS assessed_by,a.confirmed AS assessment_confirmed,a.decided_at AS assessed_at
 FROM matchduck_fill f LEFT JOIN matchduck_fill_result r USING(customer,theater_id)
 LEFT JOIN matchduck_fill_decisions d USING(customer,theater_id)
 LEFT JOIN matchduck_fill_assessments a USING(customer,theater_id)
 ORDER BY f.customer,f.theater_id";

// Session::query caps desktop results. Read ordered pages, including the last partial one.
fn read(session: &Session, sql: &str, rows: &mut Vec<Record>) -> Result<()> {
    let mut offset = 0;
    loop {
        let page = session.query(&format!("{sql} LIMIT 500 OFFSET {offset}"))?;
        let n = page.rows.len();
        for row in page.rows {
            rows.push(Record::new(Value::Object(
                page.columns.iter().cloned().zip(row).collect(),
            )));
        }
        if n < 500 {
            break;
        }
        offset += n;
    }
    Ok(())
}

fn import(reference: &Path, files: Vec<PathBuf>) -> Result<(Vec<Record>, Vec<Value>)> {
    let mut decisions = BTreeMap::new();
    let mut packages = Vec::new();
    for path in files {
        if path.extension().is_some_and(|x| x == "json") {
            let v: Value = serde_json::from_slice(&fs::read(&path)?)?;
            let name = v["customer"]
                .as_str()
                .ok_or("missing decisions customer")?
                .to_lowercase();
            if decisions.insert(name, (path, v)).is_some() {
                return Err("only one decisions snapshot per customer".into());
            }
        } else {
            packages.push(path);
        }
    }
    if packages.is_empty() {
        return Err("provide a customer package".into());
    }
    packages.sort();
    let mut reports = vec![];
    let mut rows = vec![];
    let mut seen = BTreeSet::new();
    for path in packages {
        let scratch = Scratch::new()?;
        let session = Session::open(scratch.0.clone())?;
        let reference_report = session.open_transfer_file(reference)?;
        if reference_report.reference.is_none() {
            return Err("expected a reference package first".into());
        }
        if seen.is_empty() {
            read(&session, REFERENCE, &mut rows)?;
            reports.push(json!({"path":reference,"warnings":reference_report.warnings}));
        }
        let opened = session.open_transfer_file(&path)?;
        let customer = opened
            .customer
            .as_ref()
            .ok_or("expected customer package")?
            .customer
            .to_lowercase();
        if !seen.insert(customer.clone()) {
            return Err(format!("duplicate customer: {customer}").into());
        }
        eprintln!("{customer}: {:?}", opened.warnings);
        reports.push(json!({"path":path,"package":opened}));
        let mut review = BTreeSet::new();
        for entry in &opened.skipped {
            review.insert(entry.theater_id.clone());
        }
        if let Some((file, snapshot)) = decisions.remove(&customer) {
            let report = session.handle("loadDecisions", json!({"file":file,"mode":"keepMine"}))?;
            eprintln!(
                "{customer}: {} skipped, {} result differences, {}",
                report["skipped"].as_array().unwrap().len(),
                report["resultDifferences"].as_array().unwrap().len(),
                report["warnings"]
            );
            for field in ["skipped", "resultDifferences"] {
                for entry in report[field].as_array().ok_or("missing decisions report")? {
                    review.insert(string(&entry["theaterId"]));
                }
            }
            if report["decisions"]["conflicts"] != 0 || report["assessments"]["conflicts"] != 0 {
                return Err(format!(
                    "{customer}: resolve conflicting package and JSON decisions before importing"
                )
                .into());
            }
            reports.push(json!({"path":file,"snapshot":snapshot,"report":report}));
        }
        let start = rows.len();
        read(&session, CUSTOMER, &mut rows)?;
        for row in &mut rows[start..] {
            if review.contains(&row.id) {
                row.details["import_review"] = json!(true);
            }
        }
    }
    if !decisions.is_empty() {
        return Err("decisions without corresponding customer package".into());
    }
    rows.sort_by(|a, b| (&a.customer, &a.id).cmp(&(&b.customer, &b.id)));
    Ok((rows, reports))
}

const USAGE:&str="Usage: matchduck-sync [update] DATABASE REFERENCE.matchduck CUSTOMER.matchduck ... [DECISIONS.json ...]
       matchduck-sync regroup DATABASE
       matchduck-sync admin DATABASE [PORT]
       matchduck-sync serve DATABASE IP:PORT [ADMIN_PORT]";

fn existing(path: &Path) -> Result<(fs::File, Connection)> {
    let file = fs::OpenOptions::new().read(true).write(true).open(path)?;
    file.try_lock()
        .map_err(|_| "Directory busy. Stop the admin server before updating.")?;
    let mut db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")?;
    db.prepare("SELECT c.uuid,c.reference_ffa,g.state,r.evidence,i.report FROM cinemas c,match_groups g,records r,imports i LIMIT 0")?;
    match db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? {
        0 => {
            let tx = db.transaction()?;
            tx.execute_batch(include_str!("migration.sql"))?;
            tx.execute_batch(include_str!("reference.sql"))?;
            tx.commit()?;
        }
        1 => {
            let tx = db.transaction()?;
            tx.execute_batch(include_str!("reference.sql"))?;
            tx.commit()?;
        }
        2 => {}
        _ => return Err("unknown directory schema version".into()),
    }
    Ok((file, db))
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1).map(PathBuf::from);
    let first = args.next().ok_or(USAGE)?;
    if first == Path::new("admin") || first == Path::new("serve") {
        let path = args.next().ok_or(USAGE)?;
        let bind = if first == Path::new("serve") {
            let addr = args
                .next()
                .ok_or(USAGE)?
                .to_string_lossy()
                .parse::<std::net::SocketAddr>()?;
            if !matches!(addr.ip(),std::net::IpAddr::V4(ip) if ip.is_private()||ip.is_loopback())
                || addr.port() == 0
            {
                return Err(
                    "Choose a specific private IPv4 or loopback address and nonzero port".into(),
                );
            }
            Some(addr)
        } else {
            None
        };
        let port = args
            .next()
            .map(|p| p.to_string_lossy().parse::<u16>())
            .transpose()?
            .unwrap_or(8788);
        if port == 0 || args.next().is_some() {
            return Err(USAGE.into());
        }
        let (_guard, mut db) = existing(&path)?;
        return admin::serve(&mut db, port, &path, bind);
    }
    if first == Path::new("regroup") {
        let path = args.next().ok_or(USAGE)?;
        if args.next().is_some() {
            return Err(USAGE.into());
        }
        let (_guard, mut db) = existing(&path)?;
        return regroup::run(&mut db);
    }
    let update = first == Path::new("update");
    let output = if update {
        args.next().ok_or(USAGE)?
    } else {
        first
    };
    let reference = args.next().ok_or(USAGE)?;
    if update {
        let (_guard, mut db) = existing(&output)?;
        let (rows, reports) = import(&reference, args.collect())?;
        return incremental::update(&mut db, &rows, &reports);
    }
    if output.try_exists()? {
        return Err("refusing to overwrite an existing directory database".into());
    }
    let (rows, reports) = import(&reference, args.collect())?;
    let mut db = Connection::open_in_memory()?;
    build(&mut db, &rows, &reports)?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let _file = options.open(&output)?;
    db.execute(
        "VACUUM INTO ?1",
        [output.to_str().ok_or("invalid output path")?],
    )?;
    Ok(())
}

// Number equality alone cannot establish even a candidate pair. In particular
// a bad customer number must not join two otherwise unrelated components.
fn groups(rows: &[Record]) -> Vec<(Vec<usize>, &'static str)> {
    let mut blocks: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut edges = vec![BTreeSet::new(); rows.len()];
    for (i, r) in rows.iter().enumerate() {
        let mut candidates = BTreeSet::new();
        for k in r.key.blocks() {
            let bucket = blocks.entry(k).or_default();
            candidates.extend(bucket.iter().copied());
            bucket.push(i);
        }
        for j in candidates {
            let other = &rows[j];
            let verdict = compare(&r.key, &other.key).verdict;
            // Keep plausible moves and renames available for review. These weak
            // pairs never pass the all-pairs check for automatic linking.
            if verdict == Verdict::Same
                || (matches!(verdict, Verdict::SameName | Verdict::SameAddress)
                    && r.ffa.is_some()
                    && r.ffa == other.ffa)
            {
                edges[i].insert(j);
                edges[j].insert(i);
            }
        }
    }
    let mut seen = vec![false; rows.len()];
    let mut result = vec![];
    for i in 0..rows.len() {
        if seen[i] {
            continue;
        }
        let mut pending = vec![i];
        let mut group = vec![];
        while let Some(j) = pending.pop() {
            if std::mem::replace(&mut seen[j], true) {
                continue;
            }
            group.push(j);
            pending.extend(edges[j].iter().filter(|&&k| !seen[k]));
        }
        group.sort_unstable();
        let members: Vec<_> = group.iter().map(|&j| &rows[j]).collect();
        result.push((group, classify(&members)));
    }
    // Distinct venues can carry the same reference number. Never allocate
    // that number to either UUID automatically (cinemas.reference_ffa is unique).
    let mut owners = BTreeMap::new();
    let mut disputed = BTreeSet::new();
    for (group, (indices, _)) in result.iter().enumerate() {
        for &i in indices {
            if rows[i].customer.is_none()
                && let Some(n) = rows[i].ffa
                && let Some(previous) = owners.insert(n, group)
                && previous != group
            {
                disputed.extend([previous, group]);
            }
        }
    }
    for group in disputed {
        result[group].1 = "shared reference number";
    }
    result
}

fn exact_venue(a: &Record, b: &Record, street: f64) -> bool {
    let name = |r: &Record| string(&r.details["name"]).trim().to_lowercase();
    street == 1.0
        && name(a) == name(b)
        && a.details["postal_code"] == b.details["postal_code"]
        && a.details["postal_code"]
            .as_str()
            .is_some_and(|p| !p.trim().is_empty())
}

fn classify(group: &[&Record]) -> &'static str {
    let numbers: BTreeSet<_> = group
        .iter()
        .filter(|r| r.customer.is_none())
        .filter_map(|r| r.ffa)
        .collect();
    if numbers.len() > 1 {
        return "conflicting numbers";
    }
    if group.iter().any(|r| r.blocked()) {
        return "restricted evidence";
    }
    // A cinema and its outdoor screenings can share a name and a building.
    // Do not infer the reference number across indoor/outdoor formats.
    if let Some(reference) = numbers.first()
        && group
            .iter()
            .filter_map(|r| r.ffa)
            .any(|n| (n >= 1_000_000) != (*reference >= 1_000_000))
    {
        return "inconsistent venue";
    }
    // A customer's differing number is a data-quality flag. Require stronger
    // address evidence before resolving such a discrepancy without review.
    let discrepancy = group.iter().any(|r| r.status == "differs")
        || group
            .iter()
            .filter_map(|r| r.ffa)
            .collect::<BTreeSet<_>>()
            .len()
            > 1;
    let mut customers = BTreeSet::new();
    for (i, r) in group.iter().enumerate() {
        if let Some(name) = &r.customer
            && !customers.insert(name.to_lowercase())
        {
            return "multiple records at one customer";
        }
        // Pairwise agreement prevents A~B and B~C from silently merging A and C.
        if group[..i].iter().any(|other| {
            let m = compare(&r.key, &other.key);
            // The desktop scorer tolerates a different house number for
            // near-identical names, halving the street score in that case.
            m.verdict != Verdict::Same
                || m.street <= 0.5
                || (discrepancy && !exact_venue(r, other, m.street))
        }) {
            return "inconsistent venue";
        }
    }
    if group.len() == 1 && group[0].customer.is_some() {
        return "unlinked";
    }
    "linked"
}

fn build(db: &mut Connection, rows: &[Record], reports: &[Value]) -> Result<()> {
    let tx = db.transaction()?;
    tx.execute_batch(include_str!("schema.sql"))?;
    tx.execute_batch(include_str!("migration.sql"))?;
    tx.execute_batch(include_str!("reference.sql"))?;
    for report in reports {
        tx.execute("INSERT INTO imports VALUES (?)", [report.to_string()])?;
    }
    for (i, (indices, state)) in groups(rows).into_iter().enumerate() {
        let i = i64::try_from(i)?;
        let number = indices
            .iter()
            .map(|&j| &rows[j])
            .find(|r| r.customer.is_none())
            .and_then(|r| r.ffa);
        let id = (state == "linked").then(|| Uuid::new_v4().to_string());
        if let Some(uuid) = &id {
            let trusted = indices.iter().any(|&j| rows[j].customer.is_none());
            tx.execute(
                "INSERT INTO cinemas(uuid,reference_ffa) VALUES (?,?)",
                params![uuid, number.filter(|_| trusted)],
            )?;
        }
        tx.execute(
            "INSERT INTO match_groups VALUES (?,?,?)",
            params![i, state, id],
        )?;
        for j in indices {
            let r = &rows[j];
            tx.execute(
                "INSERT INTO records VALUES (?,?,?,?,?,?,?)",
                params![
                    i,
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
    tx.commit()?;
    let mut q = db.prepare("SELECT * FROM summary ORDER BY state")?;
    for row in q.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })? {
        let (state, count, records) = row?;
        println!("{state}: {count} groups, {records} customer records");
    }
    for (label, sql) in [
        ("Across customers", "SELECT count(*) FROM shared_cinemas"),
        (
            "Potential additional fills for review",
            "SELECT count(*) FROM suggestions",
        ),
    ] {
        println!(
            "{label}: {}",
            db.query_row(sql, [], |r| r.get::<_, i64>(0))?
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn venue(customer: &str, number: Option<i64>) -> Record {
        Record::new(
            json!({"customer":customer,"theater_id":"1","name":"Gloria","street":"Markt 12","city":"Berlin","postal_code":"10115","number":number,"origin":"customer"}),
        )
    }
    #[test]
    fn unnumbered_cinemas_can_match() {
        let rows = [venue("B", None), venue("A", None)];
        assert_eq!(groups(&rows), vec![(vec![0, 1], "linked")]);
    }
    #[test]
    fn customer_number_is_not_an_identity_key() {
        let a = venue("A", Some(4567));
        let b = venue("B", Some(4568));
        assert_eq!(classify(&[&a, &b]), "linked");
        let c = Record::new(
            json!({"customer":"C","number":4567,"name":"Atlas","street":"Wall 14","city":"Hamburg"}),
        );
        assert_eq!(
            groups(&[a, c]),
            vec![(vec![0], "unlinked"), (vec![1], "unlinked")]
        );
    }
    #[test]
    fn same_name_with_different_house_numbers_needs_review() {
        let a = venue("A", Some(1234));
        let b = Record::new(
            json!({"customer":"B","name":"Gloria","street":"Markt 88","city":"Berlin","postal_code":"10115","number":1234}),
        );
        assert_eq!(groups(&[a, b]), vec![(vec![0, 1], "inconsistent venue")]);
    }

    #[test]
    fn no_duplicate_or_restricted_links() {
        let a = venue("A", None);
        let mut b = venue("A", None);
        assert_eq!(classify(&[&a, &b]), "multiple records at one customer");
        b.customer = Some("B".into());
        for field in [json!({"decision":"reject"}), json!({"import_review":true})] {
            b.details = field;
            assert_eq!(classify(&[&a, &b]), "restricted evidence");
        }
    }
    #[test]
    fn suggestions_require_independent_evidence() -> Result<()> {
        for (origin, count) in [
            ("customer", 0),
            ("manual", 0),
            ("auto", 0),
            ("assistant", 0),
        ] {
            let mut a = venue("A", Some(1234));
            a.origin = origin.into();
            let mut db = Connection::open_in_memory()?;
            build(&mut db, &[a, venue("B", None)], &[])?;
            assert_eq!(
                db.query_row("SELECT count(*) FROM suggestions", [], |r| r
                    .get::<_, i64>(0))?,
                count
            );
        }
        Ok(())
    }
    #[test]
    fn reference_only_is_retained_and_disputes_are_held() -> Result<()> {
        let reference = Record::new(json!({"number":1234,"status":"single","origin":"reference"}));
        let disputed = Record::new(json!({"number":1235,"status":"disputed","origin":"reference"}));
        let mut db = Connection::open_in_memory()?;
        build(&mut db, &[reference, disputed], &[])?;
        assert_eq!(
            db.query_row("SELECT group_concat(reference_ffa) FROM cinemas", [], |r| r
                .get::<_, String>(0))?,
            "1234"
        );
        Ok(())
    }
}

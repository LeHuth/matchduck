"""Export small, read-only batches of directory evidence for AI review."""
import argparse
import hashlib
import json
import sqlite3
from pathlib import Path

PRIORITIES = ("conflicting numbers", "inconsistent venue", "multiple records at one customer",
              "restricted evidence", "identity review", "shared reference number")
PRIORITY_SQL = Path(__file__).with_name("src").joinpath("review_priority.sql").read_text()


def potential_fills(db):
    if not db.execute("SELECT 1 FROM sqlite_master WHERE name='reference_state'").fetchone():
        return None  # Older pilot databases lack reference approval data.
    return dict(db.execute(PRIORITY_SQL))


def review_order(case, impact):
    return (-impact.get(case["group"], 0), PRIORITIES.index(case["reason"]),
            len(case["records"]), case["group"])


FIELDS = (
    "source", "source_id", "name", "street", "postal_code", "city",
    "current_ffa", "proposed_ffa", "reason", "decision", "decision_number",
    "decided_by", "confirmed", "note", "assessment", "assessment_note", "import_review",
)


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def groups(db, categories):
    # Read a consistent snapshot even if someone is correcting a group concurrently.
    if not db.in_transaction:
        db.execute("BEGIN")
    latest = {}
    if db.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='team_events'").fetchone():
        for (raw,) in db.execute("SELECT payload FROM team_events ORDER BY id"):
            event = json.loads(raw)
            key = event["customer"].casefold(), event["theaterId"]
            latest[key] = {k: event[k] for k in ("action", "ffa", "revision", "at")}
    for category in categories:
        rows = db.execute("""
            SELECT group_id, r.rowid, customer, theater_id, ffa, origin, status, evidence
            FROM match_groups JOIN records r USING(group_id)
            WHERE cinema_uuid IS NULL AND state=? ORDER BY group_id, r.rowid
        """, (category,))
        by_group = {}
        for group_id, row_id, customer, theater_id, ffa, origin, status, raw in rows:
            evidence = json.loads(raw)
            record = {k: evidence[k] for k in FIELDS if evidence.get(k) is not None}
            record.update(row=row_id, ffa=ffa, origin=origin, status=status)
            if customer is not None:
                record.update(customer=customer, theater_id=theater_id)
                event = latest.get((customer.casefold(), theater_id))
                if event:
                    record["latest_team_decision"] = event
            by_group.setdefault(group_id, []).append(record)
        for group_id, records in by_group.items():
            group = dict(group=group_id, reason=category, records=records)
            group["fingerprint"] = hashlib.sha256(canonical(group).encode()).hexdigest()
            yield group


def pending_groups(db, categories):
    if not db.in_transaction:
        db.execute("BEGIN")
    reviewed = set()
    if db.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='ai_assessments'").fetchone():
        reviewed.update(row[0] for row in db.execute("SELECT fingerprint FROM ai_assessments"))
    for case in groups(db, categories):
        if case["fingerprint"] not in reviewed:
            yield case


def export(database, output, categories, batch_size, *, priority_only=False):
    db = sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True)
    try:
        db.execute("BEGIN")
        impact = potential_fills(db)
        cases = [g for g in pending_groups(db, categories)
                 if not priority_only or impact is None or g["group"] in impact]
        cases.sort(key=lambda g: review_order(g, impact or {}))
    finally:
        db.close()
    output.mkdir(mode=0o700)
    batches = 0
    for start in range(0, len(cases), batch_size):
        batches += 1
        with (output / f"review-{batches:03}.jsonl").open("x", encoding="utf-8") as file:
            for case in cases[start:start + batch_size]:
                file.write(canonical(case) + "\n")
    print(f"{len(cases)} groups in {batches} batches")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("output", type=Path, help="New private directory")
    parser.add_argument("--all-priorities", action="store_true")
    parser.add_argument("--batch-size", type=int, default=5)
    args = parser.parse_args()
    if args.batch_size < 1:
        parser.error("Batch size must be positive")
    export(args.database, args.output, PRIORITIES, args.batch_size, priority_only=not args.all_priorities)

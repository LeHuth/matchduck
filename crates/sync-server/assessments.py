"""Store proposed cinema groupings. This module never changes directory membership."""
import argparse
import json
import sqlite3
from pathlib import Path

from review_groups import PRIORITIES, canonical, groups

SCHEMA = """
CREATE TABLE IF NOT EXISTS ai_assessments (
    id INTEGER PRIMARY KEY,
    group_id INTEGER NOT NULL,
    fingerprint TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    model TEXT NOT NULL,
    confidence TEXT NOT NULL CHECK(confidence IN ('high','medium','low')),
    evidence TEXT NOT NULL,
    recommendation TEXT NOT NULL
)
"""
FIELDS = {"group", "fingerprint", "confidence", "clusters", "uncertain", "conflicts", "reason"}


def validate(proposal, case):
    if set(proposal) != FIELDS:
        raise ValueError(f"Incorrect assessment fields: {sorted(set(proposal) ^ FIELDS)}")
    if not case or case["fingerprint"] != proposal["fingerprint"]:
        raise ValueError("Group changed or disappeared. Request fresh evidence.")
    if proposal["confidence"] not in ("high", "medium", "low"):
        raise ValueError("Expected high, medium or low confidence")
    reason = proposal["reason"]
    conflicts = proposal["conflicts"]
    if not isinstance(conflicts, list) or any(
        not isinstance(text, str) or not text.strip() or len(text) > 4000
        for text in [reason, *conflicts]
    ):
        raise ValueError("Provide a reason and a list of conflict descriptions")
    if case["reason"] == "conflicting numbers" and not conflicts:
        raise ValueError("Describe the conflicting FFA evidence")
    clusters = proposal["clusters"]
    uncertain = proposal["uncertain"]
    if not isinstance(clusters, list) or not isinstance(uncertain, list) or any(
        not isinstance(cluster, list) or not cluster for cluster in clusters
    ):
        raise ValueError("Expected nonempty clusters and a list of uncertain rows")
    ids = uncertain + [row for cluster in clusters for row in cluster]
    if any(type(i) is not int for i in ids) or sorted(ids) != sorted(r["row"] for r in case["records"]):
        raise ValueError("Account for every group row exactly once")


def save(db, proposals, model):
    """Check all submitted evidence under one lock. Retrying an identical batch is safe."""
    if not isinstance(model, str) or not model.strip() or len(model) > 200:
        raise ValueError("A model name is required")
    if not isinstance(proposals, list) or not proposals:
        raise ValueError("Expected a nonempty list of assessments")
    with db:
        db.execute("BEGIN IMMEDIATE")
        db.execute(SCHEMA)
        current = {case["group"]: case for case in groups(db, PRIORITIES)}
        result = []
        for proposal in proposals:
            if not isinstance(proposal, dict) or type(proposal.get("group")) is not int:
                raise ValueError("Expected an integer group ID")
            case = current.get(proposal["group"])
            validate(proposal, case)
            raw = canonical(proposal)
            old = db.execute(
                "SELECT id,model,recommendation FROM ai_assessments WHERE fingerprint=?",
                (case["fingerprint"],),
            ).fetchone()
            if old:
                if old[1] != model or old[2] != raw:
                    raise ValueError("Evidence already assessed. Existing recommendation preserved.")
                result.append(old[0])
                continue
            row = db.execute("""
                INSERT INTO ai_assessments(group_id,fingerprint,model,confidence,evidence,recommendation)
                VALUES (?,?,?,?,?,?)
            """, (case["group"], case["fingerprint"], model, proposal["confidence"], canonical(case), raw))
            result.append(row.lastrowid)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("recommendations", type=Path)
    parser.add_argument("--model", required=True)
    args = parser.parse_args()
    with args.recommendations.open(encoding="utf-8") as stream:
        batch = [json.loads(line) for line in stream if line.strip()]
    db = sqlite3.connect(args.database.resolve().as_uri() + "?mode=rw", uri=True)
    try:
        db.execute("PRAGMA trusted_schema=OFF")
        print(json.dumps({"assessmentIds": save(db, batch, args.model)}))
    finally:
        db.close()

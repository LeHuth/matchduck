import json
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


class ReviewServerTest(unittest.TestCase):
    def test_impact_priority_and_deferred_scope(self):
        from review_mcp import call
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)
        root = Path(__file__).resolve().parent / "src"
        for script in ("schema.sql", "migration.sql", "reference.sql"):
            db.executescript((root / script).read_text())
        db.executescript("""
            INSERT INTO match_groups VALUES (1,'inconsistent venue',NULL),
                (2,'restricted evidence',NULL),(3,'conflicting numbers',NULL),
                (4,'conflicting numbers',NULL);
            INSERT INTO records VALUES
                (1,NULL,NULL,1234,'reference','single','{}'),
                (1,'A','1',1234,'customer','hasNumber','{}'),
                (1,'B','1',NULL,'','review','{}'),
                (2,NULL,NULL,2345,'reference','single','{}'),
                (2,'B','2',NULL,'','review','{}'),
                (2,'C','2',NULL,'','review','{}'),
                (2,'D','2',NULL,'','review','{"decision":"reject"}'),
                (3,'A','3',4567,'customer','hasNumber','{}'),
                (3,'C','3',5678,'customer','hasNumber','{}'),
                (4,NULL,NULL,6789,'reference','single','{}'),
                (4,NULL,NULL,7890,'reference','single','{}'),
                (4,'A','4',6789,'manual','review','{}'),
                (4,'B','4',NULL,'','review','{}'),
                (4,'C','4',NULL,'','review','{}'),
                (4,'D','4',NULL,'','review','{}');
        """)
        priority = call(db, "test", "directory_review_groups", {})
        self.assertEqual([(g["group"], g["potentialFills"]) for g in priority], [(4, 3), (2, 2), (1, 1)])
        self.assertEqual(len(call(db, "test", "directory_review_groups", {"scope": "all"})), 4)
        counts = call(db, "test", "directory_review_progress", {})
        self.assertEqual(counts["conflicting numbers"], {"pending": 1, "assessed": 0})

    def test_stdio_review(self):
        root = Path(__file__).resolve().parent
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "directory.sqlite"
            db = sqlite3.connect(path)
            self.addCleanup(db.close)
            db.executescript((root / "src/schema.sql").read_text())
            db.executescript("""
                INSERT INTO match_groups VALUES (0,'conflicting numbers',NULL);
                INSERT INTO records VALUES (0,'A','7',1234,'customer','review','{"name":"Köln"}'),
                                           (0,'B','8',5678,'customer','review','{}');
            """)
            with subprocess.Popen([sys.executable, "-B", str(root / "review_mcp.py"), str(path),
                                   "--model", "fixture"], text=True, stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE) as server:
                def request(method, **params):
                    packet = {"jsonrpc": "2.0", "id": 1, "method": method, "params": params}
                    server.stdin.write(json.dumps(packet) + "\n")
                    server.stdin.flush()
                    return json.loads(server.stdout.readline())["result"]

                def tool(tool_name, error=False, **args):
                    reply = request("tools/call", name="directory_" + tool_name, arguments=args)
                    text = reply["content"][0]["text"]
                    self.assertEqual(reply["isError"], error, text)
                    return text if error else json.loads(text)

                self.assertIn("tools", request("initialize")["capabilities"])
                server.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
                self.assertEqual(len(request("tools/list")["tools"]), 5)
                group = tool("review_groups")[0]["group"]
                case = tool("group_details", group=group)
                self.assertEqual(tool("find_candidates", name="KÖLN")["records"][0]["ffa"], 1234)
                tool("find_candidates", error=True, limit=0)
                proposal = dict(group=group, fingerprint=case["fingerprint"], clusters=[],
                                uncertain=[1, 2], conflicts=["FFA mismatch"], confidence="low",
                                reason="Unknown addresses")
                tool("assess_group", **proposal)
                self.assertEqual(tool("review_groups"), [])
                self.assertEqual(tool("review_progress")["conflicting numbers"]["assessed"], 1)
                with db:
                    db.execute("UPDATE records SET ffa=6789 WHERE customer='B'")
                tool("assess_group", error=True, **proposal)
                self.assertEqual(len(tool("review_groups")), 1)
                self.assertEqual(db.execute("SELECT COUNT(*) FROM cinemas").fetchone()[0], 0)
                self.assertEqual(db.execute("SELECT model FROM ai_assessments").fetchall(), [("fixture",)])
            db.close()

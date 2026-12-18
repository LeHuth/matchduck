import sqlite3
import unittest
from pathlib import Path

from assessments import save
from review_groups import PRIORITIES, pending_groups


class AssessmentTest(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        self.db.executescript(Path(__file__).with_name("src").joinpath("schema.sql").read_text())
        self.db.executescript("""
            INSERT INTO match_groups VALUES (0,'conflicting numbers',NULL);
            INSERT INTO records VALUES (0,'A','7',1234,'customer','review','{}'),
                                       (0,'B','7',5678,'customer','review','{}');
        """)
        case = self.pending()[0]
        self.proposal = dict(group=0, fingerprint=case["fingerprint"], confidence="low",
                             clusters=[], uncertain=[1, 2], conflicts=["1234 vs 5678"],
                             reason="No address evidence.")

    def pending(self):
        with self.db:
            return list(pending_groups(self.db, PRIORITIES))

    def test_retry_and_changed_evidence(self):
        for _ in range(2):
            self.assertEqual(save(self.db, [self.proposal], "test"), [1])
        self.assertEqual(self.pending(), [])
        with self.assertRaises(ValueError):
            save(self.db, [dict(self.proposal, reason="different")], "test")
        self.db.execute("UPDATE records SET ffa=9999 WHERE customer='B'")
        self.db.commit()
        self.assertEqual(len(self.pending()), 1)
        with self.assertRaises(ValueError):
            save(self.db, [self.proposal], "test")
        self.assertEqual(self.db.execute("SELECT count(*) FROM cinemas").fetchone()[0], 0)
        self.assertEqual(self.db.execute("SELECT count(*) FROM ai_assessments").fetchone()[0], 1)

    def test_invalid_batch_rolls_back(self):
        for ids in ([1], [1, 1], [1, 3], [True, 2]):
            with self.assertRaises(ValueError):
                save(self.db, [self.proposal, dict(self.proposal, uncertain=ids)], "test")
            self.assertEqual(len(self.pending()), 1)

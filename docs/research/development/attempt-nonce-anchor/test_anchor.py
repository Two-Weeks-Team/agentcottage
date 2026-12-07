from contextlib import closing
import hashlib
import json
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest


HERE = Path(__file__).resolve().parent
RESERVATION = HERE.parent / "attempt-nonce-journal"
FIXTURE = HERE / "fixture"
ORACLE = json.loads((FIXTURE / "oracle.json").read_bytes())
ALPHA = RESERVATION / "fixture/alpha.json"
BETA = RESERVATION / "fixture/beta.json"


def pin(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


class CheckpointOracle(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.directory = Path(directory.name)
        self.database = self.directory / "journal.sqlite"
        self.execute(RESERVATION / "journal.py", "init", self.database, "synthetic-journal-a")
        self.reserve(self.database, ALPHA)

    def execute(self, program, *arguments, expected=0, diagnostic=None):
        result = subprocess.run(
            [sys.executable, "-B", str(program), *map(str, arguments)],
            capture_output=True, timeout=5, check=False,
        )
        self.assertEqual(result.returncode, expected, result.stderr)
        if expected:
            self.assertEqual(result.stdout, b"")
            self.assertIn(diagnostic, result.stderr.decode())
        else:
            self.assertEqual(result.stderr, b"")
        return result.stdout

    def reserve(self, database, batch):
        self.execute(RESERVATION / "journal.py", "reserve", database, batch, pin(batch))

    def verify(self, database, label, expectation, *, diagnostic=None, wrong_digest=False):
        checkpoint = FIXTURE / f"checkpoint-{label}.json"
        return self.execute(
            HERE / "anchor.py", "verify", database, checkpoint, "0" * 64 if wrong_digest else pin(checkpoint),
            expected=ORACLE[expectation], diagnostic=diagnostic,
        )

    def test_exact_snapshot_matches_independent_receipts_and_accepts_append(self):
        self.reserve(self.database, BETA)
        sealed = self.execute(HERE / "anchor.py", "capture", self.database)
        self.assertEqual(sealed, (FIXTURE / "checkpoint-alpha-beta.json").read_bytes())
        check = json.loads(self.verify(self.database, "alpha", "prior_pin_admits_extension"))
        self.assertEqual(check["witnessed_receipts"], 1)
        self.assertEqual(check["current_receipts"], 2)
        self.verify(self.database, "alpha-beta", "expected_full_checkpoint")

    def test_known_newer_checkpoint_rejects_older_database(self):
        self.verify(
            self.database, "alpha-beta", "older_restore_refused", diagnostic="witnessed reservation missing",
        )

    def test_untrusted_checkpoint_pin_is_refused(self):
        self.verify(self.database, "alpha", "wrong_anchor_pin_refused",
                    diagnostic="checkpoint digest mismatch", wrong_digest=True)

    def test_original_receipt_does_not_hide_changed_nonce_binding(self):
        with closing(sqlite3.connect(self.database)) as db:
            with db:
                db.execute("UPDATE reservations SET request_sha256 = ?", ("00" * 32,))
        self.verify(
            self.database, "alpha", "changed_nonce_binding_refused", diagnostic="witnessed reservation changed",
        )

    def test_common_checkpoint_cannot_select_a_fork(self):
        fork = self.directory / "alternate.sqlite"
        shutil.copyfile(self.database, fork)
        self.reserve(self.database, BETA)
        self.reserve(fork, FIXTURE / "fork-batch.json")
        exits = []
        for database in (self.database, fork):
            self.verify(database, "alpha", "prior_pin_admits_extension")
            exits.append(0)
        self.assertEqual(exits, ORACLE["common_pin_admits_both_forks"])
        self.verify(fork, "alpha-beta", "newer_canonical_pin_refuses_alternate_fork",
                    diagnostic="witnessed reservation changed")


if __name__ == "__main__":
    unittest.main()

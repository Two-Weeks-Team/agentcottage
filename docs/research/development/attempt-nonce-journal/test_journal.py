import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


HERE = Path(__file__).resolve().parent
FIXTURE = HERE / "fixture"
ORACLE = json.loads((FIXTURE / "oracle.json").read_bytes())


class NonceJournalOracle(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.database = Path(directory.name) / "journal.sqlite"

    def command(self, verb, fixture, wrong_pin=False):
        source = FIXTURE / f"{fixture}.json"
        pin = "0" * 64 if wrong_pin else hashlib.sha256(source.read_bytes()).hexdigest()
        return [sys.executable, "-B", str(HERE / "journal.py"), verb, str(self.database), str(source), pin]

    def init(self, journal="synthetic-journal-a"):
        result = subprocess.run(
            [sys.executable, "-B", str(HERE / "journal.py"), "init", str(self.database), journal],
            capture_output=True, timeout=4, check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)

    def run_command(self, verb, fixture, expected, *, diagnostic=None, **kwargs):
        result = subprocess.run(
            self.command(verb, fixture, **kwargs), capture_output=True, timeout=5, check=False
        )
        self.assertEqual(result.returncode, ORACLE[expected], result.stderr)
        if result.returncode:
            self.assertEqual(result.stdout, b"")
            if diagnostic is not None:
                self.assertIn(diagnostic, result.stderr.decode())
        else:
            self.assertEqual(result.stderr, b"")
        return result.stdout

    def test_restarted_audit_recovers_original_receipt_without_reserving_again(self):
        self.init()
        first = self.run_command("reserve", "alpha", "fresh_reserve_exit")
        recovered = self.run_command("audit", "alpha", "audit_exit")
        self.assertEqual(first == recovered, ORACLE["recovery_same_receipt"])
        self.run_command("reserve", "alpha", "repeated_reserve_exit")
        receipt = json.loads(first)
        row, = receipt["attempts"]
        self.assertEqual({
            "journal_id": receipt["journal_id"], "cohort": receipt["cohort"],
            "nonce": row["nonce"], "attempt_id": row["attempt_id"],
        }, ORACLE["first"])

    def test_rehashed_request_in_foreign_cohort_cannot_consume_original_nonce(self):
        self.init()
        self.run_command("reserve", "alpha", "fresh_reserve_exit")
        self.run_command("reserve", "foreign", "cross_cohort_reserve_exit")

    def test_partial_conflict_rolls_back_first_row_and_receipt(self):
        self.init()
        self.run_command("reserve", "alpha", "fresh_reserve_exit")
        self.run_command("reserve", "conflict", "conflicting_batch_exit")
        self.run_command("audit", "conflict", "audit_of_refused_batch_exit")
        self.run_command("reserve", "beta", "fresh_after_rollback_exit")

    def test_concurrent_conflicting_processes_yield_one_reservation(self):
        self.init()
        with subprocess.Popen(self.command("reserve", "alpha"), stdout=subprocess.PIPE, stderr=subprocess.PIPE) as a:
            with subprocess.Popen(self.command("reserve", "foreign"), stdout=subprocess.PIPE, stderr=subprocess.PIPE) as b:
                stdout_a, _ = a.communicate(timeout=5)
                stdout_b, _ = b.communicate(timeout=5)
                exits = [a.returncode, b.returncode]
        self.assertEqual(sorted(exits), ORACLE["concurrent_exit_multiset"])
        for fixture, result, stdout in zip(("alpha", "foreign"), exits, (stdout_a, stdout_b)):
            if result == 0:
                self.assertEqual(self.run_command("audit", fixture, "audit_exit"), stdout)
            else:
                self.assertEqual(stdout, b"")

    def test_wrong_journal_refuses_valid_batch(self):
        self.init("different-synthetic-journal")
        self.run_command("reserve", "alpha", "wrong_journal_exit")

    def test_missing_journal_refuses_without_creating_database(self):
        self.run_command("reserve", "alpha", "missing_journal_exit", diagnostic="journal unavailable")
        self.assertFalse(self.database.exists())

    def test_wrong_batch_pin_leaves_nonce_available(self):
        self.init()
        self.run_command("reserve", "alpha", "wrong_pin_exit", wrong_pin=True)
        self.run_command("reserve", "alpha", "fresh_reserve_exit")

    def test_existing_journal_cannot_be_reset_by_initialize(self):
        self.init()
        first = self.run_command("reserve", "alpha", "fresh_reserve_exit")
        result = subprocess.run(
            [sys.executable, "-B", str(HERE / "journal.py"), "init", str(self.database), "wrong-journal"],
            capture_output=True, timeout=4, check=False,
        )
        self.assertEqual(result.returncode, ORACLE["reinitialize_exit"])
        self.assertEqual(result.stdout, b"")
        self.assertEqual(self.run_command("audit", "alpha", "audit_exit"), first)


if __name__ == "__main__":
    unittest.main()

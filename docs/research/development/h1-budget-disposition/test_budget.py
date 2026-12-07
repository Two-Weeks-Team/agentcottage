import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


HERE = Path(__file__).resolve().parent
FIXTURE = HERE / "fixture"
CASES = FIXTURE / "cases.json"
ORACLE = json.loads((FIXTURE / "oracle.json").read_bytes())


def invoke(path, pin=None):
    expected = hashlib.sha256(path.read_bytes()).hexdigest() if pin is None else pin
    return subprocess.run(
        [sys.executable, "-B", str(HERE / "budget.py"), str(path), expected],
        capture_output=True, timeout=5, check=False,
    )


class BudgetOracle(unittest.TestCase):
    def test_frozen_cases_match_literal_profile_oracle(self):
        result = invoke(CASES)
        self.assertEqual(result.returncode, 0, result.stderr)
        report = json.loads(result.stdout)
        self.assertEqual(report["contact_cap"], ORACLE["cap"])
        self.assertEqual(report["scope"], "H1 development fixture budget only")
        actual = {
            row["id"]: [row["candidate_lower"], row["candidate_upper"],
                        row["interval_relation"], row["budget_disposition"]]
            for row in report["cases"]
        }
        self.assertEqual(actual, ORACLE["case_expectations"])
        self.assertEqual(len(report["cases"]), len(actual))

    def assert_refuses(self, result, diagnostic):
        self.assertEqual(result.returncode, 2)
        self.assertEqual(result.stdout, b"")
        self.assertIn(diagnostic, result.stderr.decode())

    def test_wrong_pin_refuses_before_calculation(self):
        self.assert_refuses(invoke(CASES, "0" * 64), "fixture pin mismatch")

    def exercise_bad_case(self, mutate, diagnostic):
        data = json.loads(CASES.read_bytes())
        mutate(data["cases"])
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "altered.json"
            path.write_text(json.dumps(data, indent=2) + "\n")
            self.assert_refuses(invoke(path), diagnostic)

    def test_closed_candidate_cannot_have_pending_contacts(self):
        self.exercise_bad_case(lambda rows: rows[0]["candidate"].update(maximum_additional=1),
                               "closed candidate record has pending contacts")

    def test_negative_bound_refuses(self):
        self.exercise_bad_case(lambda rows: rows[2]["candidate"].update(confirmed=-1),
                               "candidate confirmed count must be a nonnegative integer")

    def test_boolean_is_not_a_contact_count(self):
        self.exercise_bad_case(lambda rows: rows[0]["broadcast"].update(confirmed=True),
                               "broadcast confirmed count must be a nonnegative integer")

    def test_unavailable_broadcast_cannot_claim_an_exact_count(self):
        self.exercise_bad_case(lambda rows: rows[0]["broadcast"].update(coverage="unavailable"),
                               "unavailable broadcast cannot claim a confirmed total")

    def test_repeated_id_cannot_hide_a_profile(self):
        self.exercise_bad_case(lambda rows: rows.append(rows[0]), "duplicate budget profile")


if __name__ == "__main__":
    unittest.main()

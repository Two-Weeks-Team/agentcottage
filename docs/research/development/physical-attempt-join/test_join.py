import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

STUDY = Path(__file__).resolve().parent
FIXTURE = STUDY / "fixture"


def pin(data):
    return hashlib.sha256(data).hexdigest()


class PhysicalAttemptOracle(unittest.TestCase):
    def setUp(self):
        self.sources = {
            role: json.loads((FIXTURE / f"{role}.json").read_bytes())
            for role in ("custody", "launcher", "meter")
        }
        self.attempts = self.sources["launcher"]["attempts"]
        self.contacts = self.sources["meter"]["contacts"]

    def run_join(self, *, bad_pin=None):
        with tempfile.TemporaryDirectory() as directory:
            command = [sys.executable, "-B", str(STUDY / "join.py")]
            for role, source in self.sources.items():
                data = (json.dumps(source, sort_keys=True, indent=2) + "\n").encode()
                path = Path(directory) / f"{role}.json"
                path.write_bytes(data)
                command.extend([str(path), "0" * 64 if role == bad_pin else pin(data)])
            return subprocess.run(command, capture_output=True, timeout=4, check=False)

    def refuse(self, diagnostic, **arguments):
        result = self.run_join(**arguments)
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertEqual(result.stdout, b"")
        self.assertIn(diagnostic, result.stderr.decode())

    def contact(self, attempt_id):
        return next(row for row in self.contacts if row["attempt_id"] == attempt_id)

    def test_first_join_retains_charge_and_observation_for_every_attempt(self):
        result = self.run_join()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stderr, b"")
        value = json.loads(result.stdout)
        self.assertEqual(len({row["request_sha256"] for row in value["rows"]}), 6)
        self.assertEqual([row["units"] for row in value["rows"]], [1] * 6)
        fields = ("attempt_id", "assignment_id", "phase", "retry_of", "disposition")
        reduced = {
            "matched_attempts": value["matched_attempts"],
            "recorded_contacts": value["recorded_contacts"],
            "rows": [[row[field] for field in fields] for row in value["rows"]],
        }
        self.assertEqual(reduced, json.loads((FIXTURE / "oracle.json").read_bytes()))

    def test_stale_source_pin_refuses(self):
        self.refuse("meter pin mismatch", bad_pin="meter")

    def test_independently_repinned_foreign_condition_refuses(self):
        self.attempts[2]["condition"] = "fixture-unavailable"
        self.refuse("context disagrees with custody")

    def test_missing_meter_contact_refuses(self):
        self.contacts.remove(self.contact("p-refresh"))
        self.refuse("missing meter contact")

    def test_phantom_meter_contact_refuses(self):
        self.contacts.append({**self.contacts[0], "attempt_id": "unassigned"})
        self.refuse("meter contact has no launch")

    def test_second_meter_disposition_for_same_attempt_refuses(self):
        self.contacts.append({**self.contacts[0], "disposition": "timeout"})
        self.refuse("duplicate meter attempt")

    def test_rehashed_addressed_endpoint_mismatch_refuses(self):
        self.contact("p-original")["endpoint"] = "fixture-foreign"
        self.refuse("meter identity disagrees")

    def test_missing_observation_still_requires_charge(self):
        self.contact("p-refresh")["units"] = 0
        self.refuse("exactly one contact")

    def test_retry_of_completed_attempt_refuses(self):
        self.contact("p-original")["disposition"] = "empty"
        self.refuse("ineligible retry predecessor")

    def test_retry_predecessor_cannot_come_from_different_assignment(self):
        self.attempts[2], self.attempts[3] = self.attempts[3], self.attempts[2]
        self.attempts[3]["retry_of"] = "p-broadcast"
        self.contact("p-broadcast")["disposition"] = "timeout"
        self.refuse("ineligible retry predecessor")

    def test_fresh_digest_cannot_reuse_predecessor_nonce(self):
        retry = self.attempts[2]
        request = json.loads(retry["request"])
        request["nonce"] = json.loads(self.attempts[1]["request"])["nonce"]
        retry["request"] = json.dumps(request, sort_keys=True, separators=(",", ":")) + "\n"
        retry["request_sha256"] = pin(retry["request"].encode())
        self.contact("p-retry").update(request_sha256=retry["request_sha256"], nonce=request["nonce"])
        self.refuse("reused request or nonce")


if __name__ == "__main__":
    unittest.main()

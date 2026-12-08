from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import unittest

from audit import assess
from replay import controls, replay


def duplicate_episode_control():
    _, pilot, confirmation, receipts = next(case for case in controls() if case[0] == "disjoint")
    plan = json.loads(confirmation)
    episodes = [episode for block in plan["blocks"] for episode in block["episodes"]]
    duplicate, last = episodes[0]["id"], episodes[-1]
    old_last = last["id"]
    last["id"] = duplicate
    remapped = deepcopy(receipts)
    receipt = remapped["confirmation"]
    receipt["rows"] = [row for row in receipt["rows"] if row["episode"] != duplicate]
    next(row for row in receipt["rows"] if row["episode"] == old_last)["episode"] = duplicate
    raw = json.dumps(plan, sort_keys=True).encode()
    receipt["plan_sha256"] = sha256(raw).hexdigest()
    return pilot, raw, remapped


class CohortLinkage(unittest.TestCase):
    def test_exact_outcomes_use_subject_linkage_and_keep_missingness(self):
        oracle = json.loads(Path(__file__).with_name("oracle.json").read_bytes())
        result = replay()
        self.assertEqual(set(result["cases"]), set(oracle["cases"]))
        for name, expected in oracle["cases"].items():
            with self.subTest(name=name):
                row = result["cases"][name]
                self.assertEqual([row[column] for column in oracle["columns"]], expected)

    def test_every_outcome_preserves_assigned_denominators_and_fixture_scope(self):
        result = replay()
        self.assertEqual(result["empirical_episodes_admitted"], 0)
        self.assertIsNone(result["confirmed_enrollment_floor"])
        published = json.dumps(result)
        self.assertNotIn("fixture-token-", published)
        self.assertNotIn("confirmation-fixture-operator", published)
        for row in result["cases"].values():
            self.assertEqual(row["pilot_assigned"], {"blocks": 6, "episodes": 18, "slots": 18})
            self.assertEqual(row["confirmation_assigned"], {"blocks": 12, "episodes": 36, "slots": 36})

    def test_duplicate_episode_disallows_linkage_and_preserves_the_full_denominator(self):
        result = assess(*duplicate_episode_control())
        self.assertEqual(result["confirmation_assigned"], {"blocks": 12, "episodes": 36, "slots": 36})
        self.assertEqual(result["pilot_matched_episodes"], 18)
        self.assertEqual(result["confirmation_matched_episodes"], 0)
        self.assertEqual(result["disposition"], "unresolved")

    def test_normal_entry_refuses_without_the_locked_structure_validator(self):
        completed = subprocess.run([sys.executable, "-B", str(Path(__file__).with_name("replay.py")), sys.executable],
                                   capture_output=True, check=False, timeout=5)
        self.assertEqual(completed.returncode, 2)
        self.assertEqual(completed.stdout, b"")

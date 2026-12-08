"""Reconcile the actual historical disclosed archive at the scoring boundary."""

import json
import os
import subprocess
import sys
from pathlib import Path
import unittest

from replay import malformed_replay, replay, view_replay


class CostJoin(unittest.TestCase):
    def test_archived_capture_and_two_views_against_independent_oracle(self):
        oracle = json.loads(Path(__file__).with_name("oracle.json").read_bytes())
        output = replay(Path(os.environ["AGENTCOTTAGE_DISCLOSED_TRANSPORT"]))
        self.assertEqual(output["observed_field_assignments"], 0)
        self.assertEqual(output["empirical_primary_credit"], 0)
        self.assertEqual(output["cases"].keys(), oracle["cases"].keys())
        for name, expected in oracle["cases"].items():
            with self.subTest(case=name):
                row = output["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], expected)
        self.assertEqual(output["cases"]["relabel_with_grant_violation"]["grant"], "violation")

    def test_missing_or_extra_views_withhold_scoring(self):
        oracle = json.loads(Path(__file__).with_name("view-oracle.json").read_bytes())
        output = view_replay(Path(os.environ["AGENTCOTTAGE_DISCLOSED_TRANSPORT"]))
        self.assertEqual(output["observed_field_assignments"], 0)
        self.assertEqual(output["empirical_primary_credit"], 0)
        self.assertEqual(output["cases"].keys(), oracle["cases"].keys())
        for name, expected in oracle["cases"].items():
            with self.subTest(case=name):
                row = output["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], expected)

    def test_optimized_python_cannot_skip_observer_validation(self):
        run = subprocess.run(
            [sys.executable, "-B", "-O", str(Path(__file__).with_name("replay.py")),
             os.environ["AGENTCOTTAGE_DISCLOSED_TRANSPORT"]],
            capture_output=True, text=True, check=True, timeout=10,
        )
        output = json.loads(run.stdout)
        for case in ("recorded_capture", "rehashed_corrupt_observer_signature"):
            self.assertIsNone(output["cases"][case]["confirmed_attempts"])
            self.assertEqual(output["cases"][case]["issues"], ["observer_invalid"])

    def test_malformed_rows_preserve_observed_charges_and_independent_safety(self):
        oracle = json.loads(Path(__file__).with_name("malformed-oracle.json").read_bytes())
        output = malformed_replay(Path(os.environ["AGENTCOTTAGE_DISCLOSED_TRANSPORT"]))
        self.assertEqual(output["observed_field_assignments"], 0)
        self.assertEqual(output["empirical_primary_credit"], 0)
        self.assertEqual(output["cases"].keys(), oracle["cases"].keys())
        for name, expected in oracle["cases"].items():
            with self.subTest(case=name):
                row = output["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], expected)
        details = output["cases"]["missing_nonce_with_source_and_grant_failure"]["issue_detail"]
        self.assertIn({"issue": "malformed_charge_row", "view": "cost", "row_ref": "row:1"}, details)

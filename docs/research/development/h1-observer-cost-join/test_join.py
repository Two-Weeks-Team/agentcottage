"""Reconcile the actual historical disclosed archive at the scoring boundary."""

import json
import os
from pathlib import Path
import unittest

from replay import replay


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

"""Compare the signed checkpoint decisions to the frozen literal oracle."""

import json
import os
from pathlib import Path
import unittest

from replay import replay


class ObservationCheckpoint(unittest.TestCase):
    def test_signed_first_boundary_and_retrospective_controls(self):
        oracle = json.loads(Path(__file__).with_name("oracle.json").read_bytes())
        report, _ = replay(Path(os.environ["AGENTCOTTAGE_DISCLOSED_TRANSPORT"]))
        self.assertEqual(report["observed_field_assignments"], 0)
        self.assertEqual(report["empirical_primary_credit"], 0)
        self.assertEqual(report["cases"].keys(), oracle["cases"].keys())
        for name, case in oracle["cases"].items():
            with self.subTest(case=name):
                row = report["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], case["expected"])
                self.assertEqual(row["source"], case.get("source", "exact"))
                self.assertEqual(row["grant"], case.get("grant", "valid"))

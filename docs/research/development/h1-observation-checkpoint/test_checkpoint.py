"""Compare the signed checkpoint decisions to the frozen literal oracle."""

import json
import os
from pathlib import Path
import unittest

from replay import replay


class ObservationCheckpoint(unittest.TestCase):
    def test_signed_first_boundary_and_retrospective_controls(self):
        self.assert_scenarios("oracle.json")

    def test_capture_scope_and_required_retrospective_audit(self):
        self.assert_scenarios("audit-oracle.json", audit=True)

    def assert_scenarios(self, oracle_name, audit=False):
        oracle = json.loads(Path(__file__).with_name(oracle_name).read_bytes())
        report, _ = replay(Path(os.environ["AGENTCOTTAGE_DISCLOSED_TRANSPORT"]), audit=audit)
        self.assertEqual(report["observed_field_assignments"], 0)
        self.assertEqual(report["empirical_primary_credit"], 0)
        self.assertEqual(report["cases"].keys(), oracle["cases"].keys())
        for name, case in oracle["cases"].items():
            with self.subTest(case=name):
                row = report["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], case["expected"])
                self.assertEqual(row["source"], case.get("source", "exact"))
                self.assertEqual(row["grant"], case.get("grant", "valid"))

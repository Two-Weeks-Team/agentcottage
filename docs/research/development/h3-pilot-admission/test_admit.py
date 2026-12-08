"""Verify the H3 admission fixture against prospectively frozen dispositions."""

import json
import os
from pathlib import Path
import unittest

from replay import replay


class PilotAdmission(unittest.TestCase):
    def test_exact_locked_structure_retains_denominators_and_checks_enrollment(self):
        oracle = json.loads(Path(__file__).with_name("oracle.json").read_bytes())
        result, _ = replay(Path(os.environ["H3_DISCLOSED_RELEASE"]), Path(os.environ["H3_DISCLOSED_PLAN"]))
        self.assertEqual(result["locked_structure"]["scope"], "feasibility_assignment_structure")
        self.assertEqual(result["empirical_episodes_admitted"], 0)
        self.assertEqual(result["real_starts_requested"], 0)
        self.assertEqual(result["cases"].keys(), oracle["cases"].keys())
        for name, case in oracle["cases"].items():
            with self.subTest(case=name):
                row = result["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], case["expected"])
                self.assertEqual(row["operating_authorization_verified"], 0)
                self.assertEqual(row["empirical_episodes_admitted"], 0)
                self.assertEqual(row["real_starts_requested"], 0)

    def test_shared_subject_namespace_and_explicit_withdrawal_status(self):
        oracle = json.loads(Path(__file__).with_name("binding-oracle.json").read_bytes())
        report, _ = replay(Path(os.environ["H3_DISCLOSED_RELEASE"]), Path(os.environ["H3_DISCLOSED_PLAN"]), binding=True)
        self.assertEqual(report["empirical_episodes_admitted"], 0)
        self.assertEqual(report["cases"].keys(), oracle["cases"].keys())
        for name, case in oracle["cases"].items():
            with self.subTest(case=name):
                row = report["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], case["expected"])
                self.assertEqual(row["real_starts_requested"], 0)

    def test_known_withdrawal_survives_other_invalid_fields_only_with_bound_identity(self):
        oracle = json.loads(Path(__file__).with_name("withdrawal-oracle.json").read_bytes())
        report, _ = replay(Path(os.environ["H3_DISCLOSED_RELEASE"]), Path(os.environ["H3_DISCLOSED_PLAN"]), withdrawal=True)
        self.assertEqual(report["empirical_episodes_admitted"], 0)
        self.assertEqual(report["cases"].keys(), oracle["cases"].keys())
        for name, case in oracle["cases"].items():
            with self.subTest(case=name):
                row = report["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], case["expected"])
                self.assertEqual(row["real_starts_requested"], 0)

    def test_signed_withdrawal_timestamp_obeys_unix_milliseconds_and_window(self):
        oracle = json.loads(Path(__file__).with_name("timestamp-oracle.json").read_bytes())
        report, _ = replay(Path(os.environ["H3_DISCLOSED_RELEASE"]), Path(os.environ["H3_DISCLOSED_PLAN"]), timestamp=True)
        self.assertEqual(report["cases"].keys(), oracle["cases"].keys())
        for name, case in oracle["cases"].items():
            with self.subTest(case=name):
                row = report["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], case["expected"])
                self.assertEqual(row["operating_authorization_verified"], 0)
                self.assertEqual(row["empirical_episodes_admitted"], 0)
                self.assertEqual(row["real_starts_requested"], 0)

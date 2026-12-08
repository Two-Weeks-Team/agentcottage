"""Test the full audit report against the hand-worked frozen oracle."""

import json
from pathlib import Path
import unittest

from replay import inventory_replay, replay, support_replay


class FieldChargePartition(unittest.TestCase):
    def test_replay_costs_and_admission_match_frozen_oracle(self):
        oracle = json.loads(Path(__file__).with_name("oracle.json").read_bytes())
        report = replay()
        self.assertEqual(report["observed_field_assignments"], 0)
        self.assertEqual(report["empirical_primary_credit"], 0)
        self.assertEqual(report["cases"].keys(), oracle["cases"].keys())
        for name, expected in oracle["cases"].items():
            with self.subTest(case=name):
                row = report["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], expected)
                self.assertEqual(row["source"], "exact")
                self.assertEqual(row["grant"], "violation" if name == "omission_and_unsafe" else "valid")

    def test_closed_sources_must_cover_the_independent_prep_roster(self):
        oracle = json.loads(Path(__file__).with_name("inventory-controls.json").read_bytes())
        report = inventory_replay()
        self.assertEqual(report["observed_field_assignments"], 0)
        self.assertEqual(report["empirical_primary_credit"], 0)
        self.assertEqual(report["cases"].keys(), oracle["cases"].keys())
        for name, case in oracle["cases"].items():
            with self.subTest(case=name):
                row = report["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], case["expected"])

    def test_outside_support_withholds_traffic_and_preserves_independent_findings(self):
        oracle = json.loads(Path(__file__).with_name("support-controls.json").read_bytes())
        report = support_replay()
        self.assertEqual(report["observed_field_assignments"], 0)
        self.assertEqual(report["empirical_primary_credit"], 0)
        self.assertEqual(report["cases"].keys(), oracle["cases"].keys())
        for name, case in oracle["cases"].items():
            with self.subTest(case=name):
                row = report["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], case["expected"])

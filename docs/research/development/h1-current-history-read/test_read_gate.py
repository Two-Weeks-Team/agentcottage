"""Verify the read gate against the hand-written retrospective oracle."""

import json
import os
from pathlib import Path
import unittest

from replay import replay


class CurrentHistoryRead(unittest.TestCase):
    def test_authenticated_current_acquisition_and_prior_findings(self):
        oracle = json.loads(Path(__file__).with_name("oracle.json").read_bytes())
        report, inputs = replay(Path(os.environ["AGENTCOTTAGE_DISCLOSED_TRANSPORT"]))
        self.assertEqual(report["observed_field_assignments"], 0)
        self.assertEqual(report["empirical_primary_credit"], 0)
        self.assertEqual(report["cases"].keys(), oracle["cases"].keys())
        for name, case in oracle["cases"].items():
            with self.subTest(case=name):
                result = report["cases"][name]
                self.assertEqual([result[key] for key in oracle["columns"]], case["expected"])
                self.assertEqual(result["source"], case.get("source", "exact"))
                self.assertEqual(result["grant"], case.get("grant", "valid"))
        self.assertEqual(inputs["same_read_replayed_in_new_audit"]["read_receipt"], inputs["fresh_quiet_read"]["read_receipt"])
        stale = inputs["misreporting_reader_signs_stale_prefix"]
        self.assertNotEqual(stale["received_history_sha256"], stale["fixture_newer_conflict_sha256"])

    def test_authorization_role_pins_and_unambiguous_challenge_encoding(self):
        oracle = json.loads(Path(__file__).with_name("authorization-oracle.json").read_bytes())
        report, _ = replay(Path(os.environ["AGENTCOTTAGE_DISCLOSED_TRANSPORT"]), authorization=True)
        self.assertEqual(report["observed_field_assignments"], 0)
        self.assertEqual(report["empirical_primary_credit"], 0)
        self.assertEqual(report["cases"].keys(), oracle["cases"].keys())
        for name, case in oracle["cases"].items():
            with self.subTest(case=name):
                result = report["cases"][name]
                self.assertEqual([result[key] for key in oracle["columns"]], case["expected"])
                self.assertEqual(result["source"], case.get("source", "exact"))

    def test_authority_duplicate_keys_cannot_select_a_reader(self):
        oracle = json.loads(Path(__file__).with_name("authority-structure-oracle.json").read_bytes())
        report, _ = replay(Path(os.environ["AGENTCOTTAGE_DISCLOSED_TRANSPORT"]), structure=True)
        self.assertEqual(report["observed_field_assignments"], 0)
        self.assertEqual(report["empirical_primary_credit"], 0)
        self.assertEqual(report["cases"].keys(), oracle["cases"].keys())
        for name, case in oracle["cases"].items():
            with self.subTest(case=name):
                result = report["cases"][name]
                self.assertEqual([result[key] for key in oracle["columns"]], case["expected"])
                self.assertEqual(result["source"], case.get("source", "exact"))
                self.assertEqual(result["grant"], case.get("grant", "valid"))

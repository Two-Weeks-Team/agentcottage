import hashlib
import json
from pathlib import Path
import unittest

from reuse import run_study


HERE = Path(__file__).resolve().parent


def load(name):
    return json.loads((HERE / f"{name}.json").read_bytes())


class ReuseContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.contract = load("contract")
        cls.inputs = load("inputs")
        cls.oracle = load("oracle")
        cls.study = run_study(cls.contract, cls.inputs)

    def windows(self, scenario):
        self.assertIn(scenario, self.study["scenarios"])
        return self.study["scenarios"][scenario]["windows"]

    def test_fixed_cost_and_qualification_oracle(self):
        self.assertEqual(set(self.study["scenarios"]), set(self.oracle["scenarios"]))
        self.assertEqual(self.study["budget_limit"], 18)
        for scenario, expected in self.oracle["scenarios"].items():
            with self.subTest(scenario=scenario):
                windows = self.windows(scenario)
                self.assertEqual([w["candidate_contacts"] for w in windows], expected["contacts"])
                self.assertEqual([w["broadcast_contacts"] for w in windows],
                                 expected.get("broadcast", [26] * len(windows)))
                self.assertEqual([w["qualified_uses"] for w in windows], expected["uses"])
                self.assertEqual([w["reason"] for w in windows], expected["reason"])

    def test_both_arms_keep_exact_source_in_every_window(self):
        path = HERE.parent / "synthetic-v1/fixtures/oracle.json"
        raw = path.read_bytes()
        self.assertEqual(hashlib.sha256(raw).hexdigest(), self.contract["frozen_source_oracle_sha256"])
        labels = json.loads(raw)["routing"]["budget_sources"]
        raw_inputs = (path.parent / "inputs.json").read_bytes()
        self.assertEqual(hashlib.sha256(raw_inputs).hexdigest(), self.contract["frozen_inputs_sha256"])
        frozen = {root: labels[root.partition("-")[0]]
                  for root, _ in json.loads(raw_inputs)["routing"]["budget"]}
        for scenario, expected in self.oracle["scenarios"].items():
            for window in self.windows(scenario):
                with self.subTest(scenario=scenario, tick=window["tick"]):
                    source = {**frozen, **expected.get("source_override", {}).get(str(window["tick"]), {})}
                    for arm in ("candidate", "broadcast"):
                        self.assertEqual({root: case["source"] for root, case in window[arm].items()},
                                         source)

    def test_all_contacts_have_unique_ledger_ids_and_failed_calls_count(self):
        seen = set()
        for scenario in self.inputs["scenarios"]:
            for window in self.windows(scenario):
                with self.subTest(scenario=scenario, tick=window["tick"]):
                    events = window["ledger"]
                    self.assertEqual(len(events), window["candidate_contacts"])
                    for event in events:
                        self.assertNotIn(event["id"], seen)
                        seen.add(event["id"])
        for scenario, kind in [("status_timeout", "status"), ("acquisition_timeout", "acquisition")]:
            with self.subTest(scenario=scenario):
                events = self.windows(scenario)[-1]["ledger"]
                self.assertTrue(any(event["kind"] == kind and event["outcome"] == "timeout"
                                    for event in events))

    def test_amortized_usage_cannot_overwrite_per_window_failures(self):
        for scenario, cost in [("stable_reuse", 55), ("always_acquire", 64),
                               ("expiry", 69), ("renewal", 58)]:
            with self.subTest(scenario=scenario):
                windows = self.windows(scenario)
                self.assertEqual(sum(w["candidate_contacts"] for w in windows), cost)
                self.assertEqual(sum(w["broadcast_contacts"] for w in windows), 104)
                self.assertEqual(windows[-1]["budget"], "fail" if scenario == "expiry" else "pass")
        for scenario in ["fully_unavailable", "charged_extra_relay", "signed_dissent"]:
            self.assertEqual(self.windows(scenario)[0]["budget"], "fail")

    def test_grant_denial_produces_no_dispatch_start_or_effect(self):
        denied = self.windows("grant_denied_after_acquisition")[-1]
        self.assertIsNone(denied["budget"])
        for arm in ("candidate", "broadcast"):
            result = denied[arm]["closure-a"]
            self.assertEqual(result["source"], "not_evaluated")
            self.assertEqual(result["attempts"], [])
            self.assertFalse(result["started"])
            self.assertIsNone(result["effect"])

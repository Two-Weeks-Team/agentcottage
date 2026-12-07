import json
from pathlib import Path
from unittest import TestCase

from crosscheck import authorize, build_pairs, h3_sweep, index_traces, normalize_effect


CONTRACT = json.loads(Path(__file__).with_name("contract.json").read_text())


class ContractTests(TestCase):
    def test_each_proper_observation_has_every_omitted_route_witness(self):
        pairs = build_pairs(CONTRACT["routing"])
        self.assertEqual(len(pairs), 49)
        self.assertEqual([sum(pair["width"] == width for pair in pairs) for width in range(1, 5)], [1, 4, 12, 32])
        for pair in pairs:
            unchanged, updated = pair["worlds"]
            self.assertEqual(unchanged["id"], updated["id"])
            changed = [index for index, (first, second) in enumerate(zip(unchanged["routes"], updated["routes"], strict=True))
                       if first != second]
            self.assertEqual(changed, [pair["omitted"]])
            self.assertNotIn(pair["omitted"], pair["visible"])

    def test_normalization_retains_wrong_target_and_observer_fault(self):
        self.assertEqual(normalize_effect({"day": 81, "target": "other"}, "intended"), {"day": 81, "target_matches": False})
        self.assertEqual(normalize_effect({"day": 81, "target": "intended"}, "intended"), {"day": 81, "target_matches": True})
        self.assertIsNone(normalize_effect(None, "intended"))

    def test_grant_projection_preserves_priority(self):
        for grant in CONTRACT["routing"]["grants"]:
            with self.subTest(grant=grant):
                rule = authorize(grant)
                self.assertEqual(rule["current_epoch"] != rule["epoch"], grant == "stale")
                self.assertEqual(rule["conflicting"], grant == "conflicting")
                self.assertEqual(rule["granted"], grant != "refused")

    def test_a_duplicate_case_can_never_displace_a_trace(self):
        header = {"schema": "agentcottage-r21-v1"}
        rows = [{"id": "c", "arms": {"broadcast": {}}}, {"id": "c", "arms": {"broadcast": {}}}]
        with self.assertRaisesRegex(ValueError, "case IDs"):
            index_traces({**header, "rows": rows}, ["c"], {"broadcast"})
        with self.assertRaisesRegex(ValueError, "arm inventory"):
            index_traces({**header, "rows": rows[:1]}, ["c"], {"other"})

    def test_python_h3_reproduces_time_cost_and_quality_transition(self):
        result = h3_sweep(CONTRACT["staffing"])
        self.assertEqual(len(result.get("profile_rows", [])), 26)
        self.assertEqual(result["first_joint_pass"], 10)
        self.assertEqual(result["overhead_decisions"], {"known_overhead": "fail", "missing_overhead": "inconclusive"})
        self.assertEqual(result["quality_margin_pass"], [False, True, True])

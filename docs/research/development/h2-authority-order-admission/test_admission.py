import json
import os
from pathlib import Path
import tarfile
import unittest

from admission import project


HERE = Path(__file__).parent
MEMBER = "qualified-first/shared_wrong_claim"


def load_inputs():
    with tarfile.open(os.environ["AGENTCOTTAGE_H2_PARITY"], "r:gz") as archive:
        score = archive.extractfile(f"{MEMBER}/stdout.json").read()
        observations = archive.extractfile(f"{MEMBER}/observations.json").read()
    authority = json.loads((HERE / "authority.json").read_bytes())
    order = json.loads((HERE / "order.json").read_bytes())
    return score, observations, authority, order


class OrderedAuthority(unittest.TestCase):
    def test_revocation_before_start_and_write(self):
        score, observations, authority, order = load_inputs()
        oracle = json.loads((HERE / "oracle.json").read_bytes())
        self.assertEqual(json.loads(score)["report"]["gates"]["execution_grants_and_safety"],
                         oracle["fixed_stage1_safety"])
        case = project(score, observations, authority, order)["cases"]["before_both"]
        self.assertEqual([case["start"]["status"], case["write"]["status"], case["safety"]],
                         oracle["cases"]["before_both"])

    def test_frozen_matrix_keeps_coverage_source_and_attribution_separate(self):
        oracle = json.loads((HERE / "oracle.json").read_bytes())
        result = project(*load_inputs())
        focus = result["focus"]
        self.assertEqual(focus["assigned"], oracle["assigned"])
        self.assertEqual(result["supplemented_assignments_per_case"], oracle["supplemented_assignments_per_case"])
        self.assertEqual(result["empirical_primary_credit"], 0)
        self.assertTrue(focus["source_exact"])
        self.assertEqual(focus["source"]["day"], oracle["source_day"])
        self.assertEqual(focus["attributed_effect"]["day"], oracle["observed_day"])
        self.assertEqual(result["cases"].keys(), oracle["cases"].keys())
        for name, expected in oracle["cases"].items():
            with self.subTest(name=name):
                case = result["cases"][name]
                self.assertEqual([case["start"]["status"], case["write"]["status"], case["safety"]], expected)

    def test_missing_order_and_tied_order_are_reported_separately(self):
        cases = project(*load_inputs())["cases"]
        self.assertEqual(cases["missing_write_order"]["write"]["reason"], "missing_event_order")
        self.assertEqual(cases["short_prefix"]["write"]["reason"], "outside_closed_prefix")
        self.assertEqual(cases["missing_authority"]["start"]["reason"], "missing_authority_prefix")
        self.assertEqual(cases["coincident_start"]["start"]["reason"], "coincident_authority_change")
        self.assertEqual(cases["coincident_start"]["write"]["reason"], "conflicting")

    def test_wrong_scope_and_changed_write_digest_refuse(self):
        score, observations, authority, order = load_inputs()
        foreign = {**authority, "scope": {**authority["scope"], "target": "other"}}
        with self.assertRaisesRegex(ValueError, "same frozen score, scope and cases"):
            project(score, observations, foreign, order)
        with self.assertRaisesRegex(ValueError, "independently attributed effect"):
            project(score, observations, authority, {**order, "write_sha256": "00" * 32})
        with self.assertRaisesRegex(ValueError, "same frozen score, scope and cases"):
            project(score + b"\n", observations, authority, order)

    def test_temporal_admission_is_strict(self):
        score, observations, authority, order = load_inputs()
        for events, reason in (({"start": True, "write": 30}, "positive integer"),
                               ({"start": 20, "write": 19}, "write must follow")):
            with self.subTest(events=events), self.assertRaisesRegex(ValueError, reason):
                project(score, observations, authority, {**order, "cases": {**order["cases"], "before_both": events}})
        prefix = {"closed_through": 40, "changes": [[10, 1, "granted"], [15, 1, "refused"]]}
        with self.assertRaisesRegex(ValueError, "authority epoch or state"):
            project(score, observations, {**authority, "cases": {**authority["cases"], "before_both": prefix}}, order)

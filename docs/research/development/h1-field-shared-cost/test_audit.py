import json
from pathlib import Path
import unittest

from replay import case, load_fixture, replay


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())


class SharedPreparation(unittest.TestCase):
    def test_fixed_frame_costs_and_combined_dispositions_match_the_oracle(self):
        result = replay()
        self.assertEqual(set(result["cases"]), set(ORACLE["cases"]))
        for name, expected in ORACLE["cases"].items():
            with self.subTest(name=name):
                actual = result["cases"][name]
                self.assertEqual([actual[column] for column in ORACLE["columns"]], expected)

    def test_complete_draw_enumeration_detects_reweighting_bias(self):
        result = replay()
        self.assertEqual(result["heterogeneous"], ORACLE["heterogeneous"])
        self.assertEqual((result["observed_field_assignments"], result["empirical_primary_credit"]), (0, 0))

    def test_shared_beneficiary_order_has_no_accounting_meaning(self):
        fixture = load_fixture()
        base = case(fixture, {"shared": True})
        reversed_record = case(fixture, {"shared": True, "first_record_beneficiaries": ["broadcast", "candidate"]})
        self.assertEqual(reversed_record, base)
        for malformed in (["candidate", "candidate"], ["broadcast"], ["candidate", "broadcast", "broadcast"]):
            with self.subTest(malformed=malformed):
                refused = case(fixture, {"shared": True, "first_record_beneficiaries": malformed})
                self.assertEqual((refused["physical_confirmed"], refused["decision"]), (7, "inconclusive"))

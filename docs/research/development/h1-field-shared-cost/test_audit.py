import json
from pathlib import Path
import unittest

from replay import replay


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

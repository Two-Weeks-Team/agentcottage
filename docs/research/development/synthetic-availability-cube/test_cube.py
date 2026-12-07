import json
from pathlib import Path
from unittest import TestCase

from cube import check_cube, load_model


ROOT = Path(__file__).parent
CONTRACT = json.loads((ROOT / "contract.json").read_text())


class AvailabilityTests(TestCase):
    @classmethod
    def setUpClass(cls):
        cls.model = load_model(ROOT.parent / "synthetic-v1", "active", CONTRACT)
        cls.aggregate, cls.detail = check_cube(CONTRACT, *cls.model)

    def test_only_two_three_route_omissions_and_full_coverage_pass(self):
        rows = self.aggregate["results"]
        self.assertEqual(len(rows), 16)
        self.assertEqual({row["coverage"]: row["candidate_units"] for row in rows if row["threshold_met"]},
                         {"0111": 18, "1011": 18, "1111": 16})
        self.assertEqual(rows[0]["candidate_units"], 26)
        self.assertEqual(rows[-1]["broadcast_units"], 26)

    def test_all_192_candidate_and_broadcast_sources_match_the_original_labels(self):
        cases = [case for row in self.detail["patterns"] for case in row["cases"]]
        self.assertEqual(len(cases), 192)
        for case in cases:
            self.assertEqual(case["candidate_source"], case["oracle_source"])
            self.assertEqual(case["broadcast_source"], case["oracle_source"])
        self.assertEqual(self.detail["exact_case_decisions"], 192)

    def test_additional_calls_have_separate_headroom(self):
        rows = {row["coverage"]: row for row in self.detail["patterns"]}
        self.assertIsNone(rows["1110"]["additional_allowed_contacts"])
        self.assertEqual(rows["0111"]["additional_allowed_contacts"], 0)
        self.assertEqual(rows["1011"]["additional_allowed_contacts"], 0)
        self.assertEqual(rows["1111"]["additional_allowed_contacts"], 2)

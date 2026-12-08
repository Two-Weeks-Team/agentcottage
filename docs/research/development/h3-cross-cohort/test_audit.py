import json
from pathlib import Path
import unittest

from replay import replay


class CohortLinkage(unittest.TestCase):
    def test_exact_outcomes_use_subject_linkage_and_keep_missingness(self):
        oracle = json.loads(Path(__file__).with_name("oracle.json").read_bytes())
        result = replay()
        self.assertEqual(set(result["cases"]), set(oracle["cases"]))
        for name, expected in oracle["cases"].items():
            with self.subTest(name=name):
                row = result["cases"][name]
                self.assertEqual([row[column] for column in oracle["columns"]], expected)

    def test_every_outcome_preserves_assigned_denominators_and_fixture_scope(self):
        result = replay()
        self.assertEqual(result["empirical_episodes_admitted"], 0)
        self.assertIsNone(result["confirmed_enrollment_floor"])
        published = json.dumps(result)
        self.assertNotIn("fixture-token-", published)
        self.assertNotIn("confirmation-fixture-operator", published)
        for row in result["cases"].values():
            self.assertEqual(row["pilot_assigned"], {"blocks": 6, "episodes": 18, "slots": 18})
            self.assertEqual(row["confirmation_assigned"], {"blocks": 12, "episodes": 36, "slots": 36})

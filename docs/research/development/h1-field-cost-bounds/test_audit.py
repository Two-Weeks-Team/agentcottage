import json
from pathlib import Path
import unittest

from traffic import assess


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_text())


class FieldCostBounds(unittest.TestCase):
    def test_missing_capture_does_not_certify_threshold(self):
        case = next(row for row in ORACLE if row["case"] == "missing_candidate_upper")
        self.assertEqual(assess(case["weights"], case["costs"]), case["expected"])


if __name__ == "__main__":
    unittest.main()

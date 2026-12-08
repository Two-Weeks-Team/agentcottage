import json
from pathlib import Path
import unittest

from sampling import assess


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())


def stratum(name, population, sample, candidate=(0, 26), broadcast=(26, 26)):
    return {"id": name, "population_size": population, "sample": sample,
            "support": {"candidate": candidate, "broadcast": broadcast}}


def observed(candidate, broadcast=26, source="exact", grant="valid"):
    return {"candidate": [candidate, candidate], "broadcast": [broadcast, broadcast],
            "source": source, "grant": grant}


class SamplingBoundary(unittest.TestCase):
    def test_complete_census_preserves_exact_gate(self):
        result = assess([stratum("unit", 1, ["a"], (0, None), (0, None))], {"a": observed(7, 10)})
        self.assertEqual(result["decision"], ORACLE["literal_decisions"]["census_equality"])

    def test_favorable_point_estimate_does_not_certify_sample(self):
        result = assess([stratum("sparse", 26, ["a"])], {"a": observed(18)})
        self.assertEqual(result["point_savings"], ORACLE["favorable_point_ratio"])
        self.assertEqual(result["decision"], ORACLE["literal_decisions"]["favorable_point_known_uncertainty"])

    def test_same_cost_with_unobserved_grant_is_inconclusive(self):
        result = assess([stratum("unit", 1, ["a"])], {"a": observed(18, grant="unknown")})
        self.assertEqual(result["decision"], ORACLE["literal_decisions"]["same_contacts_unknown_grant"])


if __name__ == "__main__":
    unittest.main()

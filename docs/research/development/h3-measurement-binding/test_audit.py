import copy
import unittest

from audit import AuditError, audit
from cases import case_inputs, fixture

ORACLE = fixture("oracle")
BASELINE = ORACLE["baseline"]


class MeasurementBindingTests(unittest.TestCase):
    def test_baseline_keeps_observed_zero_and_missing_bounds_separate(self):
        bundle, pins = case_inputs("baseline")
        self.assertEqual(audit(bundle, pins), BASELINE)


def endpoint_test(name, expected):
    def test(self):
        group, episode, endpoint, status, low, high = expected
        bundle, pins = case_inputs(name)
        before = copy.deepcopy(bundle)
        target = copy.deepcopy(BASELINE)
        target["episodes"][episode][endpoint] = [status, low, high]
        if low is None:
            target["disposition"] = "withheld"
        self.assertEqual(audit(bundle, pins), target, group)
        self.assertEqual(bundle, before)
    return test


def bundle_test(name, expected):
    def test(self):
        bundle, pins = case_inputs(name)
        with self.assertRaisesRegex(AuditError, f"^{expected}$"):
            audit(bundle, pins)
    return test


for case, expected in ORACLE["cases"].items():
    setattr(MeasurementBindingTests, f"test_{case}", endpoint_test(case, expected))
for case, expected in ORACLE["bundle_failures"].items():
    setattr(MeasurementBindingTests, f"test_{case}", bundle_test(case, expected))


if __name__ == "__main__":
    unittest.main(verbosity=2)

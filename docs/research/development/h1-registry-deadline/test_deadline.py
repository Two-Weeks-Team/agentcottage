import json
from pathlib import Path
import unittest

from deadline import arrival_disposition, timeout_mask


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())


class TimingBoundary(unittest.TestCase):
    def test_exact_cutoff_is_a_paid_timeout_in_this_fixture(self):
        self.assertEqual(arrival_disposition(100, 100), "timeout")

    def test_boundary_and_invalid_times_are_separate(self):
        for elapsed, result in ((0, "delivered"), (99, "delivered"), (100, "timeout"), (101, "timeout")):
            with self.subTest(elapsed=elapsed):
                self.assertEqual(arrival_disposition(elapsed, 100), result)
        for elapsed in (-1, None, True, 99.5):
            with self.subTest(elapsed=elapsed), self.assertRaisesRegex(ValueError, "nonnegative integer"):
                arrival_disposition(elapsed, 100)

    def test_all_frozen_profiles_keep_independent_timeout_masks(self):
        cutoff = ORACLE["fixture"]["cutoff"]
        for name, case in ORACLE["cases"].items():
            with self.subTest(name=name):
                self.assertEqual(timeout_mask(case["arrivals"], cutoff), case["timeout_mask"])

from itertools import combinations_with_replacement, product
import json
from pathlib import Path
import unittest

from replay import cases, replay
from audit import before


class OfflineClosure(unittest.TestCase):
    def test_frozen_cases_require_matching_terminal_proof_and_current_journal(self):
        oracle = json.loads(Path(__file__).with_name("oracle.json").read_bytes())
        result = replay()
        self.assertEqual(set(result["cases"]), set(oracle["cases"]))
        for name, expected in oracle["cases"].items():
            with self.subTest(name=name):
                row = result["cases"][name]
                self.assertEqual([row[key] for key in oracle["columns"]], expected)

    def test_known_committed_start_survives_pending_terminal(self):
        fixture = next(row for row in cases() if row[0] == "committed_with_pending_terminal")
        result = replay()
        self.assertEqual(result["cases"][fixture[0]]["retained_committed_start_sha256"], fixture[2]["observation"]["start_sha256"])
        self.assertEqual((result["live_device_observations"], result["empirical_primary_credit"], result["starts_issued"]), (0, 0, 0))

    def test_order_matches_pointwise_reference_across_small_intervals(self):
        bounds = tuple(combinations_with_replacement(range(4), 2))
        for left, right in product(bounds, repeat=2):
            with self.subTest(left=left, right=right):
                point_pairs = product(range(left[0], left[1] + 1), range(right[0], right[1] + 1))
                self.assertEqual(before(list(left), list(right)), all(a < b for a, b in point_pairs))

from collections import Counter
from fractions import Fraction
from itertools import combinations_with_replacement, product
import json
from pathlib import Path
import sys
import unittest

from traffic import assess


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_text())
WEIGHTS = {"one": "1/2", "two": "3/2"}


def finite_oracle(intervals):
    margins = []
    savings = []
    zero_denominator = False
    choices = [range(lower, upper + 1) for lower, upper in intervals]
    for first_candidate, first_broadcast, second_candidate, second_broadcast in product(*choices):
        candidate = Fraction(first_candidate + 3 * second_candidate, 2)
        broadcast = Fraction(first_broadcast + 3 * second_broadcast, 2)
        margins.append(7 * broadcast - 10 * candidate)
        if broadcast:
            savings.append(1 - candidate / broadcast)
        else:
            zero_denominator = True
    if not savings:
        disposition = "zero_broadcast"
    elif zero_denominator:
        disposition = "positive_broadcast_unverified"
    elif min(savings) >= Fraction(3, 10):
        disposition = "meets"
    elif max(savings) < Fraction(3, 10):
        disposition = "misses"
    else:
        disposition = "inconclusive"
    return {"assigned": 2, "lower": str(min(margins)), "upper": str(max(margins)), "traffic": disposition}


def finite_checks():
    intervals = list(combinations_with_replacement(range(3), 2))
    for cell in product(intervals, repeat=4):
        costs = {
            "one": {"candidate": cell[0], "broadcast": cell[1]},
            "two": {"candidate": cell[2], "broadcast": cell[3]},
        }
        yield cell, finite_oracle(cell), assess(WEIGHTS, costs)


def check_literals():
    for case in ORACLE:
        yield case["case"], case["expected"], assess(case["weights"], case["costs"])


class FieldCostBounds(unittest.TestCase):
    def test_missing_capture_does_not_certify_threshold(self):
        case = next(row for row in ORACLE if row["case"] == "missing_candidate_upper")
        self.assertEqual(assess(case["weights"], case["costs"]), case["expected"])

    def test_frozen_literal_cases(self):
        for name, expected, result in check_literals():
            with self.subTest(name=name):
                self.assertEqual(result, expected)

    def test_finite_sweep_matches_every_completed_world_range(self):
        examined = 0
        for cell, expected, result in finite_checks():
            with self.subTest(cell=cell):
                self.assertEqual(result, expected)
            examined += 1
        self.assertEqual(examined, 1296)

    def test_rejects_invalid_assignment_weight_or_range(self):
        complete = {"one": {"candidate": [1, 1], "broadcast": [2, 2]}}
        invalid = [
            ({}, {}),
            ({"one": "1", "two": "1"}, complete),
            ({"one": "1"}, dict(complete, two=complete["one"])),
            ({"one": "1"}, {"one": {"candidate": [1, 1]}}),
        ]
        invalid.extend(({"one": weight}, complete) for weight in ("0", "-1", "bad", "1/0", 0.5))
        invalid.extend(
            ({"one": "1"}, {"one": {"candidate": interval, "broadcast": [2, 2]}})
            for interval in ([-1, 1], [0, 1.5], [1, 0], [True, 1], [1])
        )
        for weights, costs in invalid:
            with self.subTest(weights=weights, costs=costs):
                with self.assertRaises(ValueError):
                    assess(weights, costs)


def report():
    counts = Counter()
    for cell, expected, result in finite_checks():
        if expected != result:
            raise AssertionError((cell, expected, result))
        counts[result["traffic"]] += 1
    cases = []
    for name, expected, result in check_literals():
        if expected != result:
            raise AssertionError((name, expected, result))
        cases.append({"case": name, **result})
    print(json.dumps({"scope": "conditional arithmetic on synthetic costs",
                      "literal": cases, "finite_cells": sum(counts.values()),
                      "finite_dispositions": counts, "observed_field_assignments": 0},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    if sys.argv[1:] == ["--report"]:
        report()
    else:
        unittest.main()

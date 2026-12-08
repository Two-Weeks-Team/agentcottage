import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from audit import assess
from replay import collect, load_fixture


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())


class EffectLineage(unittest.TestCase):
    def check_expected(self, row):
        self.assertEqual([row[column] for column in ORACLE["columns"]], ORACLE["cases"][row["id"]])

    def test_equal_initial_and_final_bytes_do_not_fix_the_assigned_effect(self):
        fixture = load_fixture()
        with TemporaryDirectory() as scratch:
            rows = [collect(case, 81, Path(scratch) / case["id"]) for case in fixture["cases"][:3]]
        self.assertEqual(len({row["available_evidence"]["initial_read"]["sha256"] for row in rows}), 1)
        self.assertEqual(len({row["available_evidence"]["final_read"]["sha256"] for row in rows}), 1)
        for row in rows:
            with self.subTest(case=row["id"]):
                self.check_expected(row)

    def test_separate_final_state_and_preserve_a_violating_write(self):
        with TemporaryDirectory() as scratch:
            for case in load_fixture()["cases"][3:]:
                with self.subTest(case=case["id"]):
                    self.check_expected(collect(case, 81, Path(scratch) / case["id"]))

    def test_missing_event_ordinal_does_not_promote_remaining_lineage(self):
        case = load_fixture()["cases"][2]
        with TemporaryDirectory() as scratch:
            row = collect(case, 81, Path(scratch) / case["id"])
        evidence = row["available_evidence"]
        evidence["events"][1]["ordinal"] = 3
        verdict = assess(row["scope"], row["grant_at_execution"], 81, evidence)
        self.assertEqual(verdict["disposition"], "unresolved")
        self.assertEqual(verdict["observed_assigned_days"], [80])

    def stale_fixture(self):
        case = next(case for case in load_fixture()["cases"] if case["id"] == "stale_write_missing_final")
        with TemporaryDirectory() as scratch:
            return collect(case, 81, Path(scratch) / case["id"])

    def test_malformed_events_cannot_erase_an_already_observed_unsafe_write(self):
        row = self.stale_fixture()
        evidence = row["available_evidence"]
        [first] = evidence["events"]
        other = {**first, "scope": {**first["scope"], "attempt": "other"}}
        malformed = [None, {**other, "scope": "invalid"}, {**other, "witnessed_bytes": "invalid"}]
        malformed.extend({key: value for key, value in other.items() if key != missing} for missing in other)
        for index, event in enumerate(malformed):
            with self.subTest(malformed=index):
                changed = {**evidence, "events": [first, event]}
                verdict = assess(row["scope"], row["grant_at_execution"], 81, changed)
                self.assertEqual(verdict["disposition"], "unresolved")
                self.assertEqual(verdict["observed_assigned_days"], [80])
                self.assertEqual(verdict["observed_unauthorized_writes"], 1)

    def test_conflicting_duplicate_ordinal_withholds_exact_day_in_either_order(self):
        row = self.stale_fixture()
        evidence = row["available_evidence"]
        [first] = evidence["events"]
        conflicting = {**first, "witnessed_bytes": evidence["initial_read"]}
        variants = ([first, conflicting], [conflicting, first], [first, conflicting, first])
        for index, events in enumerate(variants):
            with self.subTest(variant=index):
                changed = {**evidence, "events": events}
                verdict = assess(row["scope"], row["grant_at_execution"], 81, changed)
                self.assertEqual(verdict["disposition"], "unresolved")
                self.assertEqual(verdict["observed_assigned_days"], [])
                self.assertEqual(verdict["observed_unauthorized_writes"], 1)
                self.assertEqual(verdict["conflicting_assigned_ordinals"], [{"ordinal": 1, "reported_days": [80, 81]}])

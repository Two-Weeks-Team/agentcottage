import json
from pathlib import Path
import unittest

from chronology import assess, fixture_events


HERE = Path(__file__).parent
TIMES = json.loads((HERE / "timelines.json").read_bytes())
ORACLE = json.loads((HERE / "oracle.json").read_bytes())


def expected_bindings():
    return {"assignment_sha256": TIMES["assignment_sha256"], "earliest_work_ms": 1000000,
            "subjects": {name: str(index) * 64 for index, name in enumerate(TIMES["baseline"], start=1)},
            "recorders": TIMES["recorders"]}


class H3Chronology(unittest.TestCase):
    def test_matching_bytes_do_not_establish_that_assessment_preceded_unblinding(self):
        expected = expected_bindings()
        result = assess(fixture_events(TIMES, "early_unblind", expected["subjects"]), expected)
        self.assertEqual(result, ORACLE["cases"]["early_unblind"])

    def test_all_frozen_chronology_cases(self):
        expected = expected_bindings()
        self.assertEqual(TIMES["alternatives"].keys(), ORACLE["cases"].keys())
        for case, oracle in ORACLE["cases"].items():
            with self.subTest(case=case):
                self.assertEqual(assess(fixture_events(TIMES, case, expected["subjects"]), expected), oracle)

    def test_unblinding_receipt_replay_is_invalid_input(self):
        expected = expected_bindings()
        events = fixture_events(TIMES, "ordered", expected["subjects"])
        with self.assertRaisesRegex(ValueError, "duplicate or invalid occurrence"):
            assess([*events, events[-1]], expected)

    def test_foreign_scope_subject_and_recorder_each_refuse(self):
        expected = expected_bindings()
        events = fixture_events(TIMES, "ordered", expected["subjects"])
        for field in ("assignment_sha256", "subject_sha256", "recorder"):
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, "assignment, subject or recorder"):
                assess([{**events[0], field: "0" * 64}, *events[1:]], expected)

    def test_invalid_clock_bounds_are_not_uncertain_evidence(self):
        expected = expected_bindings()
        events = fixture_events(TIMES, "ordered", expected["subjects"])
        for bounds in ([True, 20], [40, 20], [-1, 20], [20]):
            with self.subTest(bounds=bounds), self.assertRaisesRegex(ValueError, "integer time interval"):
                assess([{**events[0], "interval_ms": bounds}, *events[1:]], expected)

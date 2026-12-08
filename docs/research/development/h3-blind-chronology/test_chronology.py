import json
from pathlib import Path
import unittest

from chronology import assess


HERE = Path(__file__).parent
TIMES = json.loads((HERE / "timelines.json").read_bytes())
ORACLE = json.loads((HERE / "oracle.json").read_bytes())


def generate(case, expected):
    intervals = {**TIMES["baseline"], **TIMES["alternatives"][case]}
    events = []
    for ident, interval in intervals.items():
        if interval is None:
            continue
        kind = "unblinded" if ident == "extra_unblind" else ident
        events.append({"id": ident, "kind": kind, "assignment_sha256": TIMES["assignment_sha256"],
                       "subject_sha256": expected["subjects"][kind], "recorder": TIMES["recorders"][kind],
                       "interval_ms": interval})
    return events


def expected_bindings():
    return {"assignment_sha256": TIMES["assignment_sha256"], "earliest_work_ms": 1000000,
            "subjects": {name: str(index) * 64 for index, name in enumerate(TIMES["baseline"], start=1)},
            "recorders": TIMES["recorders"]}


class H3Chronology(unittest.TestCase):
    def test_matching_bytes_do_not_establish_that_assessment_preceded_unblinding(self):
        expected = expected_bindings()
        result = assess(generate("early_unblind", expected), expected)
        self.assertEqual(result, ORACLE["cases"]["early_unblind"])

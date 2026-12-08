import itertools
import json
from pathlib import Path
import unittest

from timing import assess


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())


def fixture_inputs(case):
    attempt = ORACLE["attempt"]
    clock = ORACLE["clock"]
    event = None
    if "receive" in case:
        event = {"time": case["receive"], "kind": case["kind"]}
    if "close" in case:
        event = {"time": case["close"], "kind": "close", "complete": case["complete"]}
    if event is not None:
        event.update(attempt=case.get("event_attempt", attempt), clock=case.get("event_clock", clock))
    return attempt, clock, case["send"], event, ORACLE["cutoff"]


class RegistryTiming(unittest.TestCase):
    def test_exact_and_uncertain_arrivals_keep_the_charge(self):
        for case in ORACLE["cases"][:6]:
            with self.subTest(case=case["id"]):
                self.assertEqual(assess(*fixture_inputs(case)), tuple(case["expected"]))

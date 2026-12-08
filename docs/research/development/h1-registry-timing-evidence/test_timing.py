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

    def test_absence_provenance_and_bad_times_keep_the_charge(self):
        for case in ORACLE["cases"][6:]:
            with self.subTest(case=case["id"]):
                self.assertEqual(assess(*fixture_inputs(case)), tuple(case["expected"]))

    def test_exhaustive_small_intervals_match_pointwise_oracle(self):
        for send, receive, cutoff, expected in pointwise_cases():
            event = {"kind": "claim", "time": list(receive), "attempt": "attempt", "clock": "clock"}
            projected = "claim" if expected == "delivered" else None
            with self.subTest(send=send, receive=receive, cutoff=cutoff):
                self.assertEqual(assess("attempt", "clock", list(send), event, cutoff), (expected, projected, 1))


def pointwise_cases():
    intervals = list(itertools.combinations_with_replacement(range(5), 2))
    for send, receive, cutoff in itertools.product(intervals, intervals, range(1, 5)):
        worlds = set()
        for start, finish in itertools.product(range(send[0], send[1] + 1), range(receive[0], receive[1] + 1)):
            if finish < start:
                worlds.add("inconsistent")
            elif finish < start + cutoff:
                worlds.add("delivered")
            else:
                worlds.add("timeout")
        expected = worlds.pop() if len(worlds) == 1 else "unresolved"
        yield send, receive, cutoff, expected

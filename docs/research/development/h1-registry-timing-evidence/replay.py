"""Replay the precommitted synthetic cases and preserve each result."""

from collections import Counter
import hashlib
import json
from pathlib import Path

from timing import assess


def fixture_inputs(oracle, case):
    attempt = oracle["attempt"]
    clock = oracle["clock"]
    event = None
    if "receive" in case:
        event = {"time": case["receive"], "kind": case["kind"]}
    if "close" in case:
        event = {"time": case["close"], "kind": "close", "complete": case["complete"]}
    if event is not None:
        event.update(attempt=case.get("event_attempt", attempt), clock=case.get("event_clock", clock))
    return attempt, clock, case["send"], event, oracle["cutoff"]


def replay(oracle_bytes):
    oracle = json.loads(oracle_bytes)
    rows = []
    for case in oracle["cases"]:
        attempt, clock, send, event, cutoff = fixture_inputs(oracle, case)
        status, kind, charged = assess(attempt, clock, send, event, cutoff)
        rows.append({
            "case": case["id"],
            "dispatch_time": send,
            "event": event,
            "disposition": status,
            "projected_kind": kind,
            "charged_contacts": charged,
            "matches_frozen_oracle": [status, kind, charged] == case["expected"],
        })

    return {
        "scope": "development_fixture_arithmetic",
        "oracle_sha256": hashlib.sha256(oracle_bytes).hexdigest(),
        "cutoff_synthetic_units": oracle["cutoff"],
        "attempt": oracle["attempt"],
        "clock": oracle["clock"],
        "cases": rows,
        "counts": Counter(row["disposition"] for row in rows),
        "verified_fixture_contacts": sum(row["charged_contacts"] for row in rows),
        "empirical_primary_credit": 0,
    }


if __name__ == "__main__":
    result = replay(Path(__file__).with_name("oracle.json").read_bytes())
    print(json.dumps(result, indent=2, sort_keys=True))
    raise SystemExit(0 if all(row["matches_frozen_oracle"] for row in result["cases"]) else 1)

"""Link the disclosed H3 fixture to the separately frozen chronology controls."""

from hashlib import sha256
import json
from pathlib import Path
import sys

from chronology import assess, fixture_events


HERE = Path(__file__).parent


def digest(data):
    return sha256(data).hexdigest()


def checked(path, pin):
    raw = path.read_bytes()
    if digest(raw) != pin:
        raise ValueError(f"frozen input differs: {path.name}")
    return json.loads(raw)


def audit(source, previous):
    members = json.loads((source / "contract.json").read_bytes())["members"]
    pins = dict((file, pin) for pin, file in (line.split() for line in
                (HERE / "FIXTURE-SHA256SUMS").read_text().splitlines()))
    oracle = checked(HERE / "oracle.json", pins["oracle.json"])
    timeline = checked(HERE / "timelines.json", pins["timelines.json"])
    fixture = previous / "fixture"
    plan_pin = members["plan.json"]
    plan = checked(fixture / "plan.json", plan_pin)
    prior_report = checked(previous / "result.json", digest((source / "evidence/first-result.json").read_bytes()))
    admitted = checked(previous / "admission.json", digest((source / "evidence/first-admission.json").read_bytes()))
    original = {key: admitted[key] for key in ("assigned_slots", "assigned_episodes", "pending_evaluations",
                                               "joined_evaluations", "empirical_episodes_admitted")}
    original.update(unsubmitted_slots=original["assigned_slots"] - original["pending_evaluations"] - original["joined_evaluations"],
                    unresolved_critical_incidents=prior_report["unresolved_critical_incidents"])
    if any(value != oracle[key] for key, value in original.items()):
        raise ValueError("original denominator or admissions differ from the oracle")
    if not plan_pin == timeline["assignment_sha256"] == admitted["assignment_sha256"]:
        raise ValueError("chronology fixture does not bind the original assignment")

    expected = {
        "assignment_sha256": plan_pin,
        "earliest_work_ms": min(block["window_start_unix_ms"] for block in plan["blocks"]),
        "recorders": timeline["recorders"],
        "subjects": {"assignment_committed": plan_pin, "enrollment_closed": plan_pin,
                     "blinded_queue_opened": members["evaluator-queue.json"],
                     "assessment_sealed": members["assessment.json"], "unblinded": members["export.json"]},
    }
    cases = {}
    for name, criterion in oracle["cases"].items():
        events = fixture_events(timeline, name, expected["subjects"])
        outcome = assess(events, expected)
        if outcome != criterion:
            raise ValueError(f"chronology disagrees with frozen oracle: {name}")
        cases[name] = {**outcome, "events": events}
    return {"scope": timeline["scope"], "original": original, "first_block_unchanged": prior_report["first_block"],
            "observation_sha256": admitted["observation_sha256"],
            "evaluator_reconciliation_sha256": admitted["evaluator_reconciliation_sha256"],
            "expected_binding": expected, "cases": cases, "empirical_episodes_admitted": 0}


if __name__ == "__main__":
    print(json.dumps(audit(*(Path(raw) for raw in sys.argv[1:])), indent=2, sort_keys=True))

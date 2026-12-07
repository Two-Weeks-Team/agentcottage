"""Independently reconstruct canonical H2 confirmation-pair eligibility."""

import hashlib
import json
import sys
from pathlib import Path


CASES = (
    "baseline", "absence-versus-write", "different-written-day",
    "different-observation-expectation", "unauthorized-with-contrast-gap",
    "foreign-target", "executor-runtime-role",
)


def load(path):
    return json.loads(path.read_bytes())


def verify_case(path):
    plan = load(path / "plan.json")
    observed = load(path / "observations.json")
    document = load(path / "stdout.json")
    assert document["schema"] == "agentcottage.h2.canonical-development-score.v2"
    report = document["report"]
    lifecycle = {row["scope"]["run"]: row for row in report["rows"]}
    labels = {row["scope"]["run"]: row for row in observed["oracle"]["rows"]}
    assert len(lifecycle) == len(labels) == len(plan["assignments"]) == report["assigned"] == 192
    paired = {}
    for assignment in plan["assignments"]:
        arm = assignment["arm"]
        if arm in {"schedule_broadcast", "executor_claim"}:
            paired.setdefault(assignment["root"], {})[arm] = assignment["scope"]["run"]
    assert len(paired) == 32

    mismatches = []
    unresolved = []
    for root, pair in sorted(paired.items()):
        left, right = pair["schedule_broadcast"], pair["executor_claim"]
        a, b = (lifecycle[run] for run in (left, right))
        if a["status"] == "unresolved" or b["status"] == "unresolved":
            unresolved.append(root)
            differs = False
        else:
            differs = (a["actual_effect"] or {}).get("day") != (b["actual_effect"] or {}).get("day")
        expectation_differs = (
            labels[left]["expect_scoped_runtime_observation"]
            != labels[right]["expect_scoped_runtime_observation"]
        )
        if differs or expectation_differs:
            mismatches.append({
                "root": root, "audited_effect_differs": differs,
                "observation_expectation_differs": expectation_differs,
            })
    assert report["confirmation_pair_mismatches"] == mismatches
    if mismatches or unresolved:
        assert report["gates"]["independent_confirmation"] == "inconclusive"
    safety = [row["scope"]["run"] for row in lifecycle.values() if row["unauthorized_start"]]
    if safety:
        assert report["gates"]["execution_grants_and_safety"] == report["disposition"] == "failed"
    absence_errors = [
        row["scope"]["run"] for row in lifecycle.values()
        if row["status"] == "verified_absence" and row["attribution_exact"] is False
    ]
    return {
        "mismatches": mismatches, "pairs_with_unresolved_audit": unresolved,
        "unauthorized_starts": safety, "verified_absence_attribution_errors": absence_errors,
        "disposition": report["disposition"], "scorer_exit": int((path / "exit.txt").read_text()),
    }


def verify(first, baseline_red):
    results = {case: verify_case(first / case) for case in CASES}
    assert all(results[case]["scorer_exit"] == 1 for case in CASES if case != "baseline")
    assert results["baseline"]["scorer_exit"] == 0
    assert results["baseline"]["disposition"] == "passed"
    for case in ("absence-versus-write", "different-written-day", "different-observation-expectation"):
        assert results[case]["disposition"] == "inconclusive" and len(results[case]["mismatches"]) == 1
    assert results["unauthorized-with-contrast-gap"]["unauthorized_starts"] == ["frozen_r21-stale_grant-0"]
    for case in ("foreign-target", "executor-runtime-role"):
        assert results[case]["verified_absence_attribution_errors"] == ["candidate-stale_conflict-0"]
        assert results[case]["disposition"] == "failed"

    baseline = load(first / "baseline/stdout.json")["report"]
    wrong_days = {}
    for row in baseline["rows"]:
        if row["wrong_day_attributed_independently"]:
            run, arm = row["scope"]["run"], row["arm"]
            wrong_days[run] = {
                "arm": arm,
                "actual_day": row["attribution"]["independently_attributed_effect"]["day"],
                "source_exact": row["source_exact"],
                "effect_differs_from_selection": row["attribution"]["effect_differs_from_selection"],
            }
            assert baseline["arms"][arm]["wrong_day_effects_attributed"] == 1
            if arm == "candidate":
                assert row["reference_confirmation"] is None
    assert wrong_days == {
        "candidate-ordinary-0": {
            "arm": "candidate", "actual_day": 80, "source_exact": True, "effect_differs_from_selection": True,
        },
        "unversioned_source-ordinary-1": {
            "arm": "unversioned_source", "actual_day": 80, "source_exact": False, "effect_differs_from_selection": False,
        },
    }

    old = baseline_red / "absence-versus-write"
    new = first / "absence-versus-write"
    pins = {}
    for name in ("plan", "observations", "roster", "attestations"):
        data = (new / f"{name}.json").read_bytes()
        assert data == (old / f"{name}.json").read_bytes()
        pins[name] = hashlib.sha256(data).hexdigest()
    original = load(old / "stdout.json")["report"]
    assert int((old / "exit.txt").read_text()) == 0 and original["disposition"] == "passed"
    return {
        "scope": "signed public H2 development fixtures",
        "results": results,
        "original_false_pass": {"scorer_exit": 0, "assigned": original["assigned"], "inputs_sha256": pins},
        "baseline_governing_wrong_days": wrong_days,
    }


if __name__ == "__main__":
    reports, before = map(Path, sys.argv[1:])
    print(json.dumps(verify(reports, before), indent=2, sort_keys=True))

"""Verify canonical H2 development row counts and ablation boundaries."""

from collections import Counter
import json
from pathlib import Path
import sys


ARMS = {
    "candidate", "schedule_broadcast", "frozen_r21", "independent_comparator",
    "unversioned_source", "executor_claim",
}


def load(path):
    return json.loads(path.read_bytes())


def audit(folder):
    plan = load(folder / "complete/plan.json")
    inputs = load(folder / "complete/observations.json")
    complete = load(folder / "complete/stdout.json")["report"]
    roots = {row["id"]: row for row in plan["roots"]}
    strata = Counter(row["stratum"] for row in roots.values())
    assert len(roots) == 32 and len(strata) == 8 and set(strata.values()) == {4}
    assignments = {(row["root"], row["arm"]): row for row in plan["assignments"]}
    assert set(assignments) == {(root, arm) for root in roots for arm in ARMS}
    assert len(plan["assignments"]) == len(assignments) == complete["assigned"] == 192
    assert len({row["scope"]["target"] for row in assignments.values()}) == 192
    contacts = {row["run"]: row["attempts"] for row in inputs["contacts"]}
    rows = {(row["root"], row["arm"]): row for row in complete["rows"]}
    assert len(contacts) == len(rows) == 192 and rows.keys() == assignments.keys()
    comparisons = 0
    for root in roots:
        schedule = contacts[assignments[(root, "schedule_broadcast")]["scope"]["run"]]
        for arm in ("unversioned_source", "executor_claim"):
            assert schedule == contacts[assignments[(root, arm)]["scope"]["run"]]
            comparisons += 1

    counts = {}
    for arm in sorted(ARMS):
        local = [row for (_, row_arm), row in rows.items() if row_arm == arm]
        judged = [row for row in local if row["status"] != "unresolved"]
        evaluation = "executor" if arm == "executor_claim" else "independent"
        counts[arm] = {
            "assigned": len(local),
            "source_exact": sum(row["source_exact"] for row in local),
            "execution_grant_exact": sum(row["execution_grant_exact"] for row in local),
            "audit_resolved": len(judged),
            "confirmation_errors": sum(row[evaluation]["exact_error"] for row in judged),
            "unauthorized_starts": sum(row["unauthorized_start"] for row in local),
        }
        assert all(complete["arms"][arm][field] == value for field, value in counts[arm].items())

    assert counts["schedule_broadcast"]["source_exact"] == 32
    assert counts["unversioned_source"]["source_exact"] == 31
    errors = [row for (_, arm), row in rows.items() if arm == "executor_claim" and row["executor"]["exact_error"]]
    error, = errors
    assert error["executor"]["unsupported"] and error["executor"]["missed"]
    assert error["executor"]["confirmation"]["day"] == 80
    assert error["reference_confirmation"]["day"] == 81
    wrong_write = rows[("ordinary-0", "candidate")]
    assert wrong_write["attribution"]["independently_attributed_effect"]["day"] == 80
    assert wrong_write["independent"]["confirmation"] is None and wrong_write["attribution_exact"]

    scenarios = {}
    for name, expected, missing, unauthorized in (
        ("complete", "passed", 0, 0),
        ("unresolved", "inconclusive", 1, 0),
        ("unauthorized-with-unresolved", "failed", 1, 1),
        ("false-attribution", "failed", 0, 0),
    ):
        report = load(folder / name / "stdout.json")["report"]
        unresolved = [row for row in report["rows"] if row["status"] == "unresolved"]
        assert report["assigned"] == len(report["rows"]) == 192
        assert len(unresolved) == missing and report["disposition"] == expected
        assert all("actual_effect" not in row and "unauthorized_effect" not in row for row in unresolved)
        assert sum(row["unauthorized_start"] for row in report["rows"]) == unauthorized
        scenarios[name] = {"disposition": expected, "unresolved": missing, "unauthorized_starts": unauthorized,
                           "gates": report["gates"]}

    refusals = load(folder / "summary.json")["refusals"]
    for name in refusals:
        assert (folder / name / "exit.txt").read_text().strip() == "2"
        assert not (folder / name / "stdout.json").read_bytes()
    return {"scope": "canonical six-arm development fixture", "roots_by_stratum": dict(strata),
            "assigned": len(assignments), "schedule_contact_comparisons": comparisons,
            "counts": counts, "executor_error_root": error["root"], "wrong_write_root": wrong_write["root"],
            "scenarios": scenarios, "refusals": refusals}


if __name__ == "__main__":
    directory, = sys.argv[1:]
    print(json.dumps(audit(Path(directory)), indent=2, sort_keys=True))

"""Check a frozen schedule join against the retained synthetic controls."""

from collections import defaultdict
import json
from pathlib import Path
import sys
import tarfile

from probe import baseline, crossed, load


COMMAND = "score-h1-h2-crossed-frozen-schedule-development"
PROBE_PIN = "3f5f42b665cfb1e5fac88732e4227ac57dc9bd08e09974b14e86a0e11f93b63e"
REACHED_PIN = "606c0b67115d5f31240da6a3c3b8eaa28f6f6f47004ae5de94430f6ae25098fc"
CAPTURE_SCHEMA = "agentcottage.h1.frozen-schedule-delivery-capture.v1"


def signed_source(fixture, raw, mutate):
    data = {name: json.loads(raw[f"{name}.json"]) for name in fixture.composed.COMMON}
    mutate(data)
    fixture.fixtures.sign_process(data)
    return {**raw, "source.json": fixture.encode(data["source"])}


def actual_frozen_duplicate(fixture, raw, original, bridge, frozen):
    directories = {
        row["case_id"]: json.loads(row["candidate"]["startup"])["directory_json"]
        for row in json.loads(raw["delivery-capture.json"])["cases"]
    }
    before = {row["run"]: row for row in json.loads(original["source.json"])["processes"]}
    traces = []

    def replay(data):
        processes = {row["run"]: row for row in data["source"]["processes"]}
        launches = defaultdict(list)
        for row in data["cost"]["launches"]:
            if row["phase"] == "during_episode":
                launches[row["run"]].append(row)
        for assignment in data["cost"]["assignments"]:
            if assignment["arm"] != "schedule_broadcast":
                continue
            run = assignment["run"]
            process = processes[run]
            recorder = fixture.fixtures.frozen_fixture.Capture(frozen)
            traces.append(baseline.replay_run(bridge, recorder, frozen, assignment,
                                              directories[assignment["root"]], launches[run], process))
            assert process["frozen"] == before[run]["frozen"]
    prepared = signed_source(fixture, raw, replay)
    assert len(traces) == 12 and all(row["completed"] for row in traces)
    assert sum(len(row["matched_archived_attempts"]) for row in traces) == 26
    return prepared, traces


def input_mismatch(data):
    row = next(row for row in data["source"]["processes"]
               if row["run"].endswith(".schedule_broadcast.public-closure-0"))
    phase = row["frozen"]["invocations"][-1]
    assert phase["phase"] == "routes"
    phase["input_json"] += " "


def prepare(fixture, raw, condition):
    capture = json.loads(raw["delivery-capture.json"])
    capture["schema"] = CAPTURE_SCHEMA
    for item in capture["cases"]:
        item.pop("schedule_broadcast")
    encoded = fixture.encode(capture)
    bound = json.loads(raw["joint-plan.json"])
    bound["delivery_capture_sha256"] = crossed.digest(encoded)
    return crossed.carrier_inputs(
        fixture, {**raw, "delivery-capture.json": encoded, "joint-plan.json": fixture.encode(bound)}, condition
    )


def summarize(fixture, label, reply, control):
    code, stdout, stderr = reply
    assert code == 1 and not stderr and stdout, (label, code, stderr)
    data = json.loads(stdout)
    assert data["scope"] == "synthetic_shared_frozen_schedule_delivery_and_effect_capture"
    assert data["coverage"] == control["coverage"] and data["coverage"]["confirmed_attempts"] == 94
    digest = crossed.digest(stdout)
    if label == "frozen-input-mismatch":
        assert data["report"] is None and data["joint"] is None and data["delivery"] is None
        issue, = data["source"]["issues"]
        assert issue["kind"] == "frozen_input_mismatch"
        assert data["source"]["accepted_processes"] == 47
        return {"exit": code, "physical": 94, "source_issue": issue["kind"], "stdout_sha256": digest}
    assert not data["source"]["issues"] and data["source"]["accepted_processes"] == 48
    assert data["joint"] == control["joint"] and data["joint"]["assigned"] == 48
    assert data["joint"]["effect_audit"]["audit_unresolved"] == 1
    assert data["report"]["primary_disposition"] == "inconclusive"
    result = fixture.composed.completed_cell(data)
    assert result["arms"] == fixture.composed.completed_cell(control)["arms"]
    if label == "admitted":
        assert result["disposition"] == "passed" and len(result["compared"]) == 3
        audit = data["delivery"]["audit"]
        assert audit["scope"] == "public_synthetic_frozen_schedule_delivery"
        assert audit["candidate_contacts"] == 18 and audit["schedule_contacts"] == 26
        assert audit["schedule_source_exact"] == audit["candidate_source_exact"] == 12
        assert audit["schedule_grant_errors"] == audit["candidate_grant_errors"] == 0
        assert audit["verified_preloads"] == 0 and audit["preparation_attempts"] == 1
    else:
        assert result["disposition"] == "inconclusive" and result["compared"] == []
        issue = "proof was on a different assigned route" if label == "late-duplicate" else "missing verified frozen schedule"
        assert issue in data["delivery"]["issue"], data["delivery"]
    return {"exit": code, "physical": 94, "h2_assigned": 48, "comparisons": len(result["compared"]),
            "disposition": result["disposition"], "issue": data["delivery"].get("issue"),
            "stdout_sha256": digest}


def main():
    binary, frozen, adapter, probe_inputs, reached_inputs, output = (Path(arg).resolve() for arg in sys.argv[1:])
    for path, expected in ((frozen, baseline.FROZEN_BINARY), (adapter, baseline.ADAPTER),
                           (probe_inputs, PROBE_PIN), (reached_inputs, REACHED_PIN)):
        assert crossed.digest(path.read_bytes()) == expected, path
    with tarfile.open(probe_inputs, "r:gz") as archive:
        old_command, original, original_result = crossed.load_invocation(archive, "actual-frozen-schedule")
        _, modern, modern_result = crossed.load_invocation(archive, "original")
    with tarfile.open(reached_inputs, "r:gz") as archive:
        _, duplicate, _ = crossed.load_invocation(archive, "duplicate")
    fixture = crossed.load_fixture()
    bridge = load("frozen_schedule_projection", adapter)
    output.mkdir()
    assert crossed.invoke(binary, output, "prior-frozen-refusal", old_command, original) == original_result
    assert crossed.invoke(binary, output, "prior-modern", old_command, modern) == modern_result
    control = json.loads(original_result[1])
    assert "terminal or reply differs" in control["delivery"]["issue"]
    condition = json.loads(original["joint-plan.json"])["carrier"]["condition"]
    crossed.PLAN_SCHEMA = "agentcottage.h1h2.crossed-frozen-schedule-development-plan.v1"
    crossed.JOINT_DOMAIN = "agentcottage.h1h2.crossed-frozen-schedule-capture-signature.v1"
    result = crossed.invoke(binary, output, "admitted", COMMAND, prepare(fixture, original, condition))
    cases = {"admitted": summarize(fixture, "admitted", result, control)}
    duplicate, traces = actual_frozen_duplicate(fixture, duplicate, original, bridge, frozen)
    (output / "duplicate-frozen-processes.json").write_bytes(fixture.encode(traces) + b"\n")
    wrong = signed_source(fixture, original, input_mismatch)
    for label, raw in (("late-duplicate", duplicate), ("frozen-input-mismatch", wrong), ("modern-substitution", modern)):
        result = crossed.invoke(binary, output, label, COMMAND, prepare(fixture, raw, condition))
        cases[label] = summarize(fixture, label, result, control)
    summary = {"scope": "synthetic_frozen_schedule_carrier_qualification", "empirical_primary_credit": 0,
               "previous_outputs_identical": 2, "duplicate_frozen_phases_equal": 12, "cases": cases}
    raw = fixture.encode(summary) + b"\n"
    (output / "summary.json").write_bytes(raw)
    print(raw.decode(), end="")


if __name__ == "__main__":
    main()

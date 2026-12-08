"""Check the development scorer with the actual frozen schedule process."""

from collections import defaultdict
import importlib.util
import json
from pathlib import Path
import sys
import tarfile


HERE = Path(__file__).resolve().parent


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


crossed = load("carrier_receipts", HERE.parent / "h1-crossed-carrier-admission/check.py")
baseline = load("frozen_baseline_replay", HERE.parent.parent /
                "evidence/independent/stage1-frozen-baseline-startup/replay_baselines.py")
ARCHIVE_PIN = "606c0b67115d5f31240da6a3c3b8eaa28f6f6f47004ae5de94430f6ae25098fc"
BINARY_PIN = "63781e740c661be0f6000fbde36cf8be8f5e50697159ec7f3c85f82375ccde6d"


def main():
    binary, frozen, adapter, inputs, output = (Path(arg).resolve() for arg in sys.argv[1:])
    assert crossed.digest(binary.read_bytes()) == BINARY_PIN
    assert crossed.digest(frozen.read_bytes()) == baseline.FROZEN_BINARY
    assert crossed.digest(adapter.read_bytes()) == baseline.ADAPTER
    assert crossed.digest(inputs.read_bytes()) == ARCHIVE_PIN
    with tarfile.open(inputs, "r:gz") as archive:
        command, common, original_receipt = crossed.load_invocation(archive, "reached")
    fixture = crossed.load_fixture()
    bridge = load("actual_frozen_adapter", adapter)
    effects_plan = json.loads(common["joint-plan.json"])
    condition = effects_plan["carrier"]["condition"]
    capture = json.loads(common["delivery-capture.json"])
    directories = {case["case_id"]: json.loads(case["candidate"]["startup"])["directory_json"]
                   for case in capture["cases"]}
    data = {name: json.loads(common[f"{name}.json"]) for name in fixture.composed.COMMON}
    sources = {row["run"]: row for row in data["source"]["processes"]}
    launches = defaultdict(list)
    for attempt in data["cost"]["launches"]:
        if attempt["phase"] == "during_episode":
            launches[attempt["run"]].append(attempt)
    traces = []
    for assignment in data["cost"]["assignments"]:
        if assignment["arm"] != "schedule_broadcast":
            continue
        run = assignment["run"]
        recorder = fixture.fixtures.frozen_fixture.Capture(frozen)
        traces.append(baseline.replay_run(bridge, recorder, frozen, assignment,
                                         directories[assignment["root"]], launches[run], sources[run]))
    assert len(traces) == 12 and all(row["completed"] for row in traces)
    assert sum(len(row["matched_archived_attempts"]) for row in traces) == 26
    assert sum(len(row["invocations"]) for row in traces) == 24
    fixture.fixtures.sign_process(data)
    rebound = {**common, "source.json": fixture.encode(data["source"])}
    output.mkdir()
    original = crossed.invoke(binary, output, "original", command, common)
    assert original == original_receipt
    frozen_source = crossed.invoke(binary, output, "actual-frozen-schedule", command,
                                   crossed.carrier_inputs(fixture, rebound, condition))
    code, stdout, stderr = frozen_source
    assert code == 1 and not stderr
    control, result = json.loads(original[1]), json.loads(stdout)
    assert result["coverage"] == control["coverage"] and result["coverage"]["confirmed_attempts"] == 94
    assert result["joint"] == control["joint"] and result["joint"]["assigned"] == 48
    assert result["source"]["accepted_processes"] == 48 and not result["source"]["issues"]
    assert result["source"]["checked_frozen_processes"] - control["source"]["checked_frozen_processes"] == 12
    before, after = (fixture.composed.completed_cell(report) for report in (control, result))
    assert before["arms"] == after["arms"] and before["arms"]["schedule_broadcast"]["charged"] == 26
    assert before["disposition"] == "passed" and len(before["compared"]) == 3
    assert after["disposition"] == "inconclusive" and not after["compared"]
    assert "terminal or reply differs" in result["delivery"]["issue"]
    (output / "frozen-schedule-processes.json").write_bytes(fixture.encode(traces) + b"\n")
    summary = {"scope": "disclosed_synthetic_actual_frozen_schedule_binding", "empirical_primary_credit": 0,
               "completed_frozen_schedule": 12, "actual_child_invocations": 24, "baseline_contacts": 26,
               "all_physical_confirmed": 94, "h2_unchanged": True, "h2_assignments": 48,
               "legacy_role_comparisons": 3, "actual_frozen_role_comparisons": 0,
               "scorer_exit": code, "delivery_issue": result["delivery"]["issue"],
               "stdout_sha256": crossed.digest(stdout)}
    raw = fixture.encode(summary) + b"\n"
    (output / "summary.json").write_bytes(raw)
    print(raw.decode(), end="")


if __name__ == "__main__":
    main()

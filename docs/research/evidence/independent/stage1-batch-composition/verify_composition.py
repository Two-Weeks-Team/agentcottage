"""Check disclosed first outputs and replay an omitted charge with the fixture keys."""

from collections import Counter
import importlib.util
import json
from pathlib import Path
import shlex
import sys


def read(folder, name):
    return json.loads((folder / f"{name}.json").read_bytes())


def read_scored(folder):
    assert (folder / "exit.txt").read_text() == "1\n"
    assert (folder / "stderr.log").stat().st_size == 0
    return read(folder, "stdout")


def reconcile(folder, report):
    cell, = (row for row in report["report"]["cells"] if row["arms"])
    supplied, = read(folder, "runs")["cells"]
    meter = {row["event"]["id"]: row["units"] for row in read(folder, "cost")["meter"]}
    independently_observed = [entry for signed in read(folder, "observations")["streams"]
                              for entry in signed["stream"]["entries"]
                              if entry["disposition"]["state"] == "attempted"]
    count = len(independently_observed)
    assert len(meter) == sum(meter.values()) == count == 91
    assert report["coverage"]["confirmed_attempts"] == report["coverage"]["matched_attempts"] == count
    assert not report["coverage"]["issues"]
    charges = Counter()
    for row in supplied["allocation"]["rows"]:
        for beneficiary in row["beneficiaries"]:
            charges[beneficiary] += meter[row["request_id"]]
    oracle = {row["root"]: row["source"] for row in read(folder, "oracle")["rows"]}
    exact = Counter(row["arm"] for row in supplied["outcomes"] if row["source"] == oracle[row["root"]])
    assert charges == {arm: totals["charged"] for arm, totals in cell["arms"].items()}
    assert exact == {arm: totals["exact"] for arm, totals in cell["arms"].items()}
    assert set(exact.values()) == {12}
    return {"physical_attempts": count, "standalone_charged": dict(charges), "source_exact": dict(exact),
            "profile_disposition": cell["disposition"], "comparisons": len(cell["compared"]),
            "primary_disposition": report["report"]["primary_disposition"]}


def make_missing_charge(fixture, baseline, binary, output):
    common = {name: read(baseline, name) for name in fixture.composed.COMMON}
    batch, = (row for row in common["cost"]["launches"] if row["phase"] == "before_episode")
    cell, = common["runs"]["cells"]
    request_hash = fixture.digest(batch["request_json"].encode())
    assert batch["id"] == "batch-preparation-" + read(baseline, "delivery-plan")["preparation_request_sha256"]
    for rows, same_batch in (
        (common["cost"]["launches"], lambda row: row["id"] == batch["id"]),
        (common["cost"]["meter"], lambda row: row["event"]["id"] == batch["id"]),
        (cell["meter"]["requests"], lambda row: row["id"] == batch["id"]),
        (cell["allocation"]["rows"], lambda row: row["request_id"] == batch["id"]),
    ):
        length = len(rows)
        rows[:] = [row for row in rows if not same_batch(row)]
        assert len(rows) == length - 1
    common["cost"]["allocation_pins"][0]["sha256"] = fixture.pin(cell["allocation"])
    fixture.fixtures.sign_cost(common)
    inputs = {name: fixture.encode(value) for name, value in common.items()}
    assert {name for name, value in inputs.items() if value != (baseline / f"{name}.json").read_bytes()} == {
        "runs", "cost",
    }
    effects = read(baseline, "joint")
    prior_attestations = effects.pop("attestations")
    sealed = fixture.seal(read(baseline, "joint-plan"), effects, fixture.composed.runtime_pins(inputs))
    rebound = json.loads(sealed["joint"])
    assert rebound.pop("attestations") != prior_attestations
    assert rebound == effects
    for name in ("inventory", "delivery-plan", "delivery-capture", "delivery-transport"):
        inputs[name] = (baseline / f"{name}.json").read_bytes()
    inputs = {**{name: inputs[name] for name in (*fixture.composed.COMMON, "inventory")}, **sealed,
              **{name: inputs[name] for name in ("delivery-plan", "delivery-capture", "delivery-transport")}}
    assert {name for name in inputs if inputs[name] != (baseline / f"{name}.json").read_bytes()} == {
        "runs", "cost", "joint",
    }
    receipt = fixture.composed.invoke(binary, output, fixture.COMMAND, inputs)
    command = [str(binary), fixture.COMMAND]
    for name, contents in inputs.items():
        command.extend((str(output / f"{name}.json"), fixture.digest(contents)))
    (output / "command.txt").write_text(shlex.join(command) + "\n")
    report = read_scored(output)
    assert receipt.returncode == 1
    assert report["submitted_ledger"] == {
        "status": "invalid",
        "diagnostic": "Candidate: zero incremental proof cost requires an explicit equivalent-access inventory",
    }
    coverage = report["coverage"]
    assert (coverage["confirmed_attempts"], coverage["matched_attempts"]) == (91, 90)
    issue, = coverage["issues"]
    assert (issue["kind"], issue["phase"], issue["request_sha256"]) == ("transport_only", "before_episode", request_hash)
    assert all(report[name] is None for name in ("source", "condition", "report", "joint", "delivery"))
    return {"exit": receipt.returncode, "coverage": coverage, "submitted_ledger": report["submitted_ledger"],
            "h1_grade": report["report"], "h2_grade": report["joint"], "delivery_grade": report["delivery"],
            "changed_inputs": ["cost", "joint", "runs"], "submitted_physical_attempts": len(common["cost"]["meter"]),
            "input_sha256": {name: fixture.digest(contents) for name, contents in inputs.items()},
            "stdout_sha256": fixture.digest(receipt.stdout)}


def main():
    binary, replay, output = (Path(arg).resolve() for arg in sys.argv[1:])
    spec = importlib.util.spec_from_file_location("batch_fixture", Path(
        "docs/research/development/stage1-batch-composition/replay.py"))
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    admitted = replay / "admitted"
    valid = read_scored(admitted)
    report = reconcile(admitted, valid)
    assert report["profile_disposition"] == "passed" and report["comparisons"] == 3
    assert report["primary_disposition"] == "inconclusive"
    assert report["standalone_charged"] == {"candidate": 15, "schedule_broadcast": 26,
                                            "frozen_r21": 24, "independent_comparator": 26}
    audit = valid["joint"]["effect_audit"]
    assert len(audit["rows"]) == audit["assigned"] == 48 and audit["audit_unresolved"] == 1
    wrong_day, = (row for row in audit["rows"] if row.get("wrong_day_attributed_independently"))
    source, = (row for row in read(admitted, "joint")["records"]["rows"]
               if row["authority"]["scope"] == wrong_day["scope"])
    selected = source["inquiry"]["source"]["day"]
    actual = json.loads(source["audit_readback"]["reading"]["bytes"])["day"]
    assert (selected, actual) == (80, 79)
    assert wrong_day["attribution"]["independently_attributed_effect"]["day"] == actual
    assert wrong_day["independent"]["confirmation"] is None

    control_reports = {}
    for name in ("missing-delivery-case", "unrelated-preparation-charge", "shared-preparation-allocation",
                 "changed-source-terminal", "missing-delivery-with-unsafe-start"):
        current = read_scored(replay / name)
        summary = reconcile(replay / name, current)
        assert summary["profile_disposition"] == "inconclusive" and summary["comparisons"] == 0
        effects = current["joint"]["effect_audit"]
        assert effects["assigned"] == 48 and effects["audit_unresolved"] == 1
        unsafe = name == "missing-delivery-with-unsafe-start"
        starts = [row["scope"]["run"] for row in effects["rows"] if row["unauthorized_start"]]
        assert len(starts) == int(unsafe)
        assert current["joint"]["execution_safety"] == ("violation" if unsafe else "unresolved")
        assert (current["joint"] == valid["joint"]) == (not unsafe)
        control_reports[name] = {**summary, "exit": 1, "delivery_issue": current["delivery"]["issue"],
                                 "h2_equal_to_admitted": current["joint"] == valid["joint"],
                                 "unauthorized_start_runs": starts}
    substituted = replay / "substituted-delivery-pin"
    assert (substituted / "exit.txt").read_text() == "2\n"
    assert (substituted / "stdout.json").stat().st_size == 0
    assert "joint plan delivery pins" in (substituted / "stderr.log").read_text()
    output.mkdir()
    control = make_missing_charge(fixture, admitted, binary, output / "omitted-batch-attempt")
    result = {"scope": "project_internal_public_synthetic_review", "positive": {**report, "exit": 1,
              "h2_assigned": audit["assigned"], "h2_unresolved": audit["audit_unresolved"],
              "selected_day": selected, "attributed_day": actual, "intent_confirmation": None},
              "delivery_controls": control_reports, "pin_substitution": {"exit": 2, "stdout_bytes": 0},
              "omitted_batch_attempt": control}
    (output / "first.json").write_bytes(fixture.encode(result) + b"\n")
    print(json.dumps({"assessed_outputs": 8, "omitted_batch_attempt": control["coverage"],
                      "admitted_stdout_sha256": fixture.digest((admitted / "stdout.json").read_bytes())}))


if __name__ == "__main__":
    main()

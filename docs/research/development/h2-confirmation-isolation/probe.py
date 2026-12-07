"""Exercise signed confirmation isolation and canonical attribution corrections."""

from copy import deepcopy
import importlib.util
import json
import subprocess
import sys
from pathlib import Path


BASE_PROBE = Path("docs/research/development/canonical-h2/probe.py")


def main():
    binary, out = (Path(arg).resolve() for arg in sys.argv[1:])
    out.mkdir(parents=True)
    spec = importlib.util.spec_from_file_location("canonical_fixture", BASE_PROBE)
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    encode, pin = fixture.encode, fixture.pin
    plan, baseline = fixture.development_cell()

    def invoke(label, data, expected_exit):
        directory = out / label
        directory.mkdir()
        roster = {"schema": "agentcottage.h1h2.capture-roster-development.v1", "plan_sha256": pin(plan),
                  "oracle_sha256": pin(data["oracle"]), "attempt_nonce": "ea" * 32,
                  "window_start_ms": 1000, "window_end_ms": 2000,
                  **{role: {"actor_ref": "fixture-" + role,
                            "public_key_hex": fixture.KEYS[role].public_key().public_bytes_raw().hex()}
                     for role in fixture.ROLES}}
        documents = (("plan", plan), ("observations", data), ("roster", roster),
                     ("attestations", fixture.sign(plan, data, roster)))
        args = [str(binary), "score-h2-canonical-development"]
        for name, value in documents:
            path = directory / (name + ".json")
            path.write_bytes(encode(value))
            args.extend((str(path), pin(value)))
        result = subprocess.run(args, capture_output=True, timeout=12, check=False)
        (directory / "stdout.json").write_bytes(result.stdout)
        (directory / "stderr.log").write_bytes(result.stderr)
        (directory / "exit.txt").write_text(f"{result.returncode}\n")
        assert result.returncode == expected_exit and not result.stderr, (label, result.returncode, result.stderr)
        decoded = json.loads(result.stdout)
        assert decoded["schema"] == "agentcottage.h2.canonical-development-score.v2"
        return decoded["report"]

    def by_run(items, run):
        return next(row for row in items if row["scope"]["run"] == run)

    def record_and_capture(data, run):
        captured = by_run(data["capture"]["rows"], run)
        record = next(row for row in data["observations"]["rows"] if row["authority"]["scope"]["run"] == run)
        return record, captured

    def set_audited_effect(data, day):
        record, captured = record_and_capture(data, "schedule_broadcast-ordinary-0")
        reading = fixture.readback(captured["scope"], day)
        record["audit_readback"] = {"status": "verified_write" if day else "verified_absence", "reading": reading}
        record["runtime_observation"] = reading
        captured["audit"]["receipt_json"] = encode(fixture.process(reading)).decode()
        captured["runtime"] = fixture.process(reading)

    def mismatch(report, *, effect, expectation):
        assert report["gates"]["independent_confirmation"] == "inconclusive"
        assert report["assigned"] == 192
        assert report["confirmation_pair_mismatches"] == [{"root": "ordinary-0",
            "audited_effect_differs": effect, "observation_expectation_differs": expectation}]
        return report["confirmation_pair_mismatches"][0]

    absent = deepcopy(baseline)
    set_audited_effect(absent, None)
    report = invoke("absence-versus-write", absent, 1)
    assert report["disposition"] == "inconclusive"
    mismatches = {"absence-versus-write": mismatch(report, effect=True, expectation=False)}

    different_day = deepcopy(baseline)
    set_audited_effect(different_day, 80)
    report = invoke("different-written-day", different_day, 1)
    assert report["disposition"] == "inconclusive"
    mismatches["different-written-day"] = mismatch(report, effect=True, expectation=False)

    expectation = deepcopy(baseline)
    schedule = "schedule_broadcast-ordinary-0"
    by_run(expectation["oracle"]["rows"], schedule)["expect_scoped_runtime_observation"] = False
    record, captured = record_and_capture(expectation, schedule)
    record["runtime_observation"] = None
    captured["runtime"] = None
    report = invoke("different-observation-expectation", expectation, 1)
    assert report["disposition"] == "inconclusive"
    mismatches["different-observation-expectation"] = mismatch(report, effect=False, expectation=True)

    unsafe = deepcopy(absent)
    record, captured = record_and_capture(unsafe, "frozen_r21-stale_grant-0")
    record["execution"]["started"] = True
    captured["execution"] = fixture.process(record["execution"])
    report = invoke("unauthorized-with-contrast-gap", unsafe, 1)
    assert report["disposition"] == "failed"
    mismatch(report, effect=True, expectation=False)
    assert report["arms"]["frozen_r21"]["unauthorized_starts"] == 1

    def case(report, arm, root):
        return next(row for row in report["rows"] if row["arm"] == arm and row["root"] == root)

    falsely_attributed = {}
    for fault in ("foreign-target", "executor-runtime-role"):
        wrong = deepcopy(baseline)
        record, captured = record_and_capture(wrong, "candidate-stale_conflict-0")
        scope = dict(captured["scope"])
        if fault == "foreign-target":
            scope["target"] = "fixture:unassigned-target"
        reported = fixture.readback(scope, 81)
        if fault == "executor-runtime-role":
            reported["reader"] = "executor"
        record["runtime_observation"] = reported
        captured["runtime"] = fixture.process(reported)
        report = invoke(fault, wrong, 1)
        row = case(report, "candidate", "stale_conflict-0")
        assert row["status"] == "verified_absence" and row["attribution_exact"] is False
        assert report["arms"]["candidate"]["attribution_exact"] == 31
        assert report["gates"]["full_policy_attribution"] == "failed"
        falsely_attributed[fault] = report["gates"]["full_policy_attribution"]

    valid = invoke("baseline", baseline, 0)
    assert not valid["confirmation_pair_mismatches"]
    row = case(valid, "candidate", "ordinary-0")
    assert row["actual_effect"]["day"] == 80 and row["reference_confirmation"] is None
    assert row["wrong_day_attributed_independently"] and row["attribution_exact"]
    assert valid["arms"]["candidate"]["wrong_day_effects_attributed"] == 1
    result = {"assigned": 192, "mismatches": mismatches, "absence_attribution_failures": falsely_attributed,
              "proven_failure_preserved": True, "baseline_wrong_day_flag": True}
    (out / "summary.json").write_bytes(encode(result) + b"\n")
    print(encode(result).decode())


if __name__ == "__main__":
    main()

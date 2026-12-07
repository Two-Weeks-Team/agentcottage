"""Reconcile the disclosed matrix and exercise one independently scoped carrier mismatch."""

from collections import Counter
from copy import deepcopy
import importlib.util
import json
from pathlib import Path
import shlex
import subprocess
import sys


SOURCE = Path("docs/research/development/h1-delivery-matrix/replay.py")
TARGET = ("full_preload", 0, 1)
ALTERNATE = ("full_preload", 1, 1)


def observe_profile(profile, oracle):
    totals = Counter()
    cases = profile["capture"]["cases"]
    assert len(cases) == len(oracle) == len({case["case_id"] for case in cases}) == 12
    for case in cases:
        expected = oracle[case["case_id"]]
        assert case["candidate"]["startup"] == case["schedule_broadcast"]["startup"]
        start = json.loads(case["candidate"]["startup"])
        totals["verified_preloads"] += bool(json.loads(start["preloaded_json"]))
        for arm, prefix in (("candidate", "candidate"), ("schedule_broadcast", "schedule")):
            frames = case[arm]["frames"]
            terminal = json.loads(frames[-1]["stdout"])
            responses = [json.loads(frame["stdin"])["route"] for frame in frames if "stdin" in frame]
            assert terminal["case_id"] == case["case_id"] and terminal["attempts"] == responses
            totals[f"{prefix}_contacts"] += len(responses)
            totals[f"{prefix}_source_exact"] += terminal["source"] == expected["source"]
            totals[f"{prefix}_grant_errors"] += terminal["grant"] != expected["grant"]
    preparation, = profile["transport"]["attempts"]
    assert preparation["units"] == 1 and preparation["payer"] == "candidate" and preparation["delivered"]
    assert profile["capture"]["preparation_exit"] == 0
    totals["candidate_contacts"] += preparation["units"]
    totals["preparation_attempts"] = 1
    totals["paired_source_losses"] = 0
    assert totals["candidate_source_exact"] == totals["schedule_source_exact"] == 12
    assert totals["schedule_contacts"] == 26
    totals["passed"] = totals["candidate_contacts"] * 10 <= totals["schedule_contacts"] * 7
    return dict(totals)


def main():
    binary, replay, first, output = (Path(arg).resolve() for arg in sys.argv[1:])
    spec = importlib.util.spec_from_file_location("matrix_fixture", SOURCE)
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    output.mkdir()
    oracle_path = replay / "oracle.json"
    raw_oracle = oracle_path.read_bytes()
    oracle = {row["root"]: row for row in json.loads(raw_oracle)["rows"]}
    old_result = json.loads(first.read_bytes())
    assert fixture.digest(fixture.ARCHIVE.read_bytes()) == old_result["archive_sha256"]
    previous = {(row["mode"], row["mask"], row["erased_witness"]): row for row in old_result["profiles"]}
    raw = fixture.load()
    profiles = [fixture.receipt_input(raw, raw_oracle, role, mask, mode)
                for mode in fixture.MODES for mask in range(16) for role in (1, 2, 3)]
    by_key = {fixture.key(profile): profile for profile in profiles}
    initial = json.loads((replay / "complete/stdout.json").read_bytes())
    assert initial["primary_profiles_counted"] == 0 and initial["assigned_sensitivity_profiles"] == 144
    original_rows = {fixture.key(row): row for row in initial["profiles"]}
    assert by_key.keys() == original_rows.keys() and len(by_key) == len(initial["profiles"]) == 144
    counts = Counter()
    for key, profile in by_key.items():
        score = observe_profile(profile, oracle)
        expected = previous[key]
        assert (score["candidate_contacts"], score["schedule_contacts"], score["passed"]) == (
            expected["charged"], expected["broadcast"], expected["passed"])
        actual = original_rows[key]
        assert actual["status"] == "admitted"
        assert all(actual["score"][field] == value for field, value in score.items())
        if key[0] == "route":
            counts[(key[1].bit_count(), score["candidate_contacts"], score["passed"])] += 1

    # Transfer just one archived broadcast transcript. The candidate saw no replies on this root.
    altered = deepcopy(by_key[TARGET])
    original_case = next(case for case in altered["capture"]["cases"] if case["case_id"] == "public-closure-0")
    alternate_case = next(case for case in by_key[ALTERNATE]["capture"]["cases"] if case["case_id"] == original_case["case_id"])
    assert original_case["candidate"] == alternate_case["candidate"]
    assert not any("stdin" in frame for frame in original_case["candidate"]["frames"])
    before_broadcast = original_case["schedule_broadcast"]
    original_case["schedule_broadcast"] = alternate_case["schedule_broadcast"]
    assert original_case["schedule_broadcast"] != before_broadcast
    assert observe_profile(altered, oracle) == observe_profile(by_key[TARGET], oracle)

    plan_path = replay / "matrix-plan.json"
    capture_path = output / "capture.json"
    capture = {"schema": "agentcottage.h1.sensitivity-matrix-capture.v1",
               "matrix_plan_sha256": fixture.digest(plan_path.read_bytes()),
               "profiles": [altered if fixture.key(row) == TARGET else row for row in profiles]}
    capture_path.write_bytes(fixture.encode(capture))
    argv = [str(binary), fixture.COMMAND]
    for path in (plan_path, capture_path, oracle_path):
        argv.extend((str(path), fixture.digest(path.read_bytes())))
    (output / "command.txt").write_text(shlex.join(argv) + "\n")
    receipt = subprocess.run(argv, capture_output=True, timeout=30, check=False)
    (output / "stdout.json").write_bytes(receipt.stdout)
    (output / "stderr.log").write_bytes(receipt.stderr)
    (output / "exit.txt").write_text(f"{receipt.returncode}\n")
    assert receipt.returncode == 0 and not receipt.stderr
    report = json.loads(receipt.stdout)
    assert report["primary_profiles_counted"] == 0 and report["assigned_sensitivity_profiles"] == 144
    rows = {fixture.key(row): row for row in report["profiles"]}
    assert rows.keys() == original_rows.keys() and len(report["profiles"]) == 144
    changed, = (key for key, row in rows.items() if row != original_rows[key])
    assert changed == TARGET
    withholding = rows[TARGET]
    assert withholding["status"] == "withheld" and "score" not in withholding
    assert "carrier proof disagrees with the assigned mask" in withholding["issue"]
    result = {"scope": "project_internal_public_synthetic_two_arm_sensitivity_reconciliation",
              "checked_profiles": len(rows), "ordinary_inquiry_processes_checked": len(rows) * 12 * 2,
              "primary_profiles_counted": 0, "mode_counts": initial["modes"],
              "route_by_lost_first_attachments": [{"lost": lost, "charged": charged, "passed": passed, "count": count}
                                                  for (lost, charged, passed), count in sorted(counts.items())],
              "control": {"exit": 0, "capture_sha256": argv[5], "stdout_sha256": fixture.digest(receipt.stdout),
                          "before": original_rows[TARGET], "after": withholding, "other_rows_identical": 143,
                          "candidate_transcripts_changed": 0, "schedule_transcripts_changed": 1}}
    (output / "first.json").write_bytes(fixture.encode(result) + b"\n")
    capture_path.unlink()
    print(fixture.encode(result).decode())


if __name__ == "__main__":
    main()

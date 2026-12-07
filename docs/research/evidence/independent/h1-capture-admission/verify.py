"""Reconcile the archived public H1 cost controls and their condition boundary."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys


def read(path):
    return json.loads(path.read_bytes())


def verify(binary, reference, contract, probe):
    outcome = {}
    for label, expected in contract["expected_cost"].items():
        capture = read(reference / label / "capture.json")
        counts = Counter()
        for session in json.loads(capture["cell_json"])["sessions"]:
            counts[session["arm"]] += len(session["trace"]["contacts"])
        extra = sum(request["phase"] == "before_episode" for request in capture["meter"]["requests"]
                    if request["payer"] == "candidate")
        assert [counts["candidate"] + extra, counts["schedule_broadcast"]] == expected
        outcome[label] = {"candidate_schedule": counts["candidate"], "assigned_preparation": extra, "charged": expected}

    summary = read(reference / "summary.json")["results"]["undercharge"]
    legacy_arms = read(reference / "legacy-undercharge" / "stdout.json")["report"]["arms"]
    legacy_counts = [legacy_arms[arm]["standalone_contacts"] for arm in ("candidate", "schedule_broadcast")]
    assert legacy_counts == contract["expected_fixed_capture_dispositions"]["legacy_undercharge"][1:]
    assert summary["admission"]["exit"] == contract["expected_fixed_capture_dispositions"]["capture_admission_undercharge"]
    denied = reference / "undercharge"
    assert not (denied / "stdout.json").read_bytes() and "meter disagrees" in (denied / "stderr.log").read_text()
    outcome["legacy_undercharge"] = {"exit_from_pinned_replay": 0, "charged": legacy_counts}
    outcome["capture_admission_undercharge"] = {"exit_from_pinned_replay": 2, "stdout_bytes": 0}

    original = reference / "mask-6-refresh"
    probe.mkdir()
    parts = {name: read(original / f"{name}.json") for name in ("policy", "meter", "allocation", "basis", "capture")}
    capture = parts["capture"]
    raw = capture["cell_json"]
    cell = json.loads(raw)
    assert cell["mask"] == contract["mask_assignment"]
    cell["mask"] = contract["changed_mask"]
    capture["cell_json"] = json.dumps(cell, separators=(",", ":"), ensure_ascii=False) + "\n"
    old = sha256(raw.encode()).hexdigest()
    new = sha256(capture["cell_json"].encode()).hexdigest()
    for basis in (capture["proof_basis"], parts["basis"]):
        for row in basis["rows"]:
            assert row["proof_use_ref"].startswith(old + "/")
            row["proof_use_ref"] = row["proof_use_ref"].replace(old, new, 1)
            row["existing"]["equivalent_access_ref"] = row["existing"]["equivalent_access_ref"].replace(old, new, 1)
    command = [str(binary), "audit-h1-captured-root-proof-ledger-development"]
    for name, value in parts.items():
        path = probe / f"{name}.json"
        raw_input = (json.dumps(value, separators=(",", ":")) + "\n").encode()
        path.write_bytes(raw_input)
        command.extend((str(path), sha256(raw_input).hexdigest()))
    run = subprocess.run(command, capture_output=True, timeout=5, check=False)
    (probe / "stdout.json").write_bytes(run.stdout)
    (probe / "stderr.log").write_bytes(run.stderr)
    assert run.returncode == 0 and not run.stderr
    assert json.loads(run.stdout)["report"] == read(original / "stdout.json")["report"]
    assert json.loads(capture["cell_json"])["mask"] != contract["mask_assignment"]
    outcome["condition_pin_scope"] = {"cli_exit": 0, "same_cost_report": True, "assigned_mask": contract["mask_assignment"],
                                      "submitted_mask": contract["changed_mask"], "fixed_condition_oracle_admission": "rejected"}
    return outcome


if __name__ == "__main__":
    executable, captured, plan, output = map(Path, sys.argv[1:])
    print(json.dumps(verify(executable, captured, read(plan), output), indent=2, sort_keys=True))

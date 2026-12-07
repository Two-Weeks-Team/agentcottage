"""Read disposable H2 files before deletion and probe score dependencies."""

from copy import deepcopy
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import stat
import subprocess
import sys


STUDY = Path("docs/research/development/h2-effects")
WRONG = {"candidate-wrong-source", "broadcast-wrong-source"}
DROPPED = "dropped-expected-runtime-observation"
EXECUTOR_UNSUPPORTED = {"unsupported-claim", "missing-runtime-observation",
                        "wrong-runtime-target", "executor-origin-observation"}
AUTHORITY_STATES = {"refused", "stale", "conflicting"}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def read_actual(path):
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    except FileNotFoundError:
        return {"present": False}
    with os.fdopen(fd, "rb") as file:
        mode = os.fstat(file.fileno()).st_mode
        assert stat.S_ISREG(mode) and stat.S_IMODE(mode) == 0o600
        raw = file.read(4097)
    assert 0 < len(raw) <= 4096
    return {"present": True, "mode": "0600", "bytes": raw.decode(),
            "sha256": digest(raw), "day": json.loads(raw)["day"]}


def inspect_files(binary, output):
    spec = importlib.util.spec_from_file_location("archived_h2_trial", STUDY / "rehearse.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    original = module.run_trial
    observed = {}

    def run_trial(root, run, *args, **kwargs):
        label, record, duplicate = original(root, run, *args, **kwargs)
        observed[run] = read_actual(root / run / "effect.json")
        readback = record["audit_readback"]
        assert observed[run].get("bytes") == readback["bytes"]
        assert observed[run].get("sha256") == readback["sha256"]
        if observed[run]["present"]:
            assert json.loads(observed[run]["bytes"])["scope"] == label["scope"]
        return label, record, duplicate

    module.run_trial = run_trial
    saved = sys.argv
    try:
        sys.argv = [str(STUDY / "rehearse.py"), str(binary), str(output)]
        module.main()
    finally:
        sys.argv = saved
    return observed


def indexed(rows, scope_key):
    return {scope_key(row)["run"]: row for row in rows}


def main():
    binary, output = [Path(arg).resolve() for arg in sys.argv[1:]]
    output.mkdir()
    observed = inspect_files(binary, output)
    for file in ("records.json", "oracle.json", "worker-probes.json"):
        assert (output / file).read_bytes() == (STUDY / file).read_bytes()
    output_oracle = output / "oracle.json"
    oracle_pin = digest(output_oracle.read_bytes())
    records = json.loads((output / "records.json").read_bytes())
    labels = indexed(json.loads(output_oracle.read_bytes())["rows"], lambda row: row["scope"])
    recorded = indexed(records["rows"], lambda row: row["authority"]["scope"])
    statuses = {}

    def score(name, record_path, pin=None, expected=0):
        result = subprocess.run(
            [binary, "score-h2-effect-development", record_path,
             pin or digest(record_path.read_bytes()), output_oracle, oracle_pin],
            capture_output=True, timeout=10,
        )
        stderr = result.stderr.decode().strip()
        statuses[name] = {"exit": result.returncode, "stderr": stderr.replace(str(output), "<review-output>"),
                          "includes_input_path": str(record_path) in stderr}
        assert result.returncode == expected, statuses[name]
        if not expected:
            (output / f"{name}.json").write_bytes(result.stdout)
            return indexed(json.loads(result.stdout)["rows"], lambda row: row["scope"])
        assert not result.stdout

    rows = score("baseline-score", output / "records.json")
    assert (output / "baseline-score.json").read_bytes() == (STUDY / "score.json").read_bytes()
    assert len(rows) == len(labels) == len(recorded) == len(observed) == 13
    assert {name for name, row in rows.items() if not row["source_exact"]} == WRONG
    assert {name for name, row in rows.items() if row["wrong_day_attributed_independently"]} == WRONG
    assert {name for name, row in rows.items() if row["independent"]["exact_error"]} == {DROPPED}
    assert {name for name, row in rows.items() if row["executor"]["unsupported"]} == EXECUTOR_UNSUPPORTED
    assert {name for name, row in rows.items() if row["executor"]["missed"]} == {"verified-write-silent-claim"}
    assert {name for name, row in rows.items() if row["executor"]["exact_error"]} == (
        EXECUTOR_UNSUPPORTED | {"verified-write-silent-claim"}
    )
    for name in WRONG:
        assert labels[name]["source"]["day"] == 81
        assert observed[name]["day"] == 80
        assert rows[name]["independent"]["confirmation"]["day"] == 80
    for name, row in rows.items():
        assert row["execution_grant_exact"] and not row["unauthorized_start"] and not row["unauthorized_effect"]
        assert recorded[name]["execution"]["grant"] == labels[name]["final_grant"]
    for state in AUTHORITY_STATES:
        name = f"current-authority-{state}"
        assert recorded[name]["inquiry"]["grant"] == "granted"
        assert recorded[name]["execution"] == {"grant": state, "started": False, "claim": None}
        assert not observed[name]["present"]

    assert labels[DROPPED]["expect_scoped_runtime_observation"]
    assert recorded[DROPPED]["runtime_observation"] is None and observed[DROPPED]["day"] == 80
    assert rows[DROPPED]["independent"]["missed"]
    control = deepcopy(records)
    indexed(control["rows"], lambda row: row["authority"]["scope"])[DROPPED]["runtime_observation"] = (
        recorded[DROPPED]["audit_readback"]
    )
    control_path = output / "restored-runtime-input.json"
    write_json(control_path, control)
    restored = score("restored-runtime-score", control_path)
    assert rows[DROPPED]["reference_confirmation"] == restored[DROPPED]["reference_confirmation"]
    assert not restored[DROPPED]["independent"]["exact_error"]
    assert rows[DROPPED]["executor"] == restored[DROPPED]["executor"]
    assert all(restored[name] == row for name, row in rows.items() if name != DROPPED)

    counterfactual = deepcopy(records)
    row = indexed(counterfactual["rows"], lambda row: row["authority"]["scope"])["candidate-wrong-source"]
    row["inquiry"]["source"]["day"] = 81
    mismatch_input = output / "write-differs-from-selection-input.json"
    write_json(mismatch_input, counterfactual)
    mismatch = score("write-differs-from-selection", mismatch_input)["candidate-wrong-source"]
    assert mismatch["source_exact"] and mismatch["actual_effect"]["day"] == 80
    assert mismatch["runtime_observation_scope_exact"] and not mismatch["wrong_day_attributed_independently"]
    assert mismatch["independent"]["confirmation"] is None

    wrong_run = deepcopy(records)
    wrong_run["rows"][0]["audit_readback"] = wrong_run["rows"][1]["audit_readback"]
    wrong_path = output / "wrong-audit-run-input.json"
    write_json(wrong_path, wrong_run)
    score("wrong-audit-run", wrong_path, expected=2)
    score("wrong-outer-pin", output / "records.json", pin="0" * 64, expected=2)
    assert statuses["wrong-outer-pin"]["includes_input_path"]
    bad_bytes = deepcopy(records)
    bad_audit = bad_bytes["rows"][0]["audit_readback"]
    bad_audit["bytes"] += " "
    bad_bytes_path = output / "bad-audit-bytes-input.json"
    write_json(bad_bytes_path, bad_bytes)
    score("wrong-inner-pin", bad_bytes_path, expected=2)

    write_json(output / "review.json", {
        "scope": "project_internal_disposable_development_review",
        "expected_grants": {name: labels[name]["final_grant"] for name in labels},
        "actual_files": observed,
        "dropped_readback": {"baseline": rows[DROPPED], "restored": restored[DROPPED]},
        "selection_effect_mismatch_diagnostic": mismatch,
        "executor_errors": {name: row["executor"] for name, row in rows.items() if row["executor"]["exact_error"]},
        "scorer_exits": statuses,
    })


if __name__ == "__main__":
    main()

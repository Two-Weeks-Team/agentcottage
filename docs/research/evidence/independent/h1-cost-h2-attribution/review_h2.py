"""Verify the disposable H2 file and score exits from the exact evidence executable."""

from copy import deepcopy
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import stat
import subprocess
import sys


CASE = "correct-source-wrong-write"
STUDY = Path("docs/research/development/h2-actual-attribution")
HISTORICAL = Path("docs/research/development/h2-effects")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def main():
    binary, archived_replay, output = (Path(arg).resolve() for arg in sys.argv[1:])
    module_spec = importlib.util.spec_from_file_location("frozen_rehearsal", HISTORICAL / "rehearse.py")
    harness = importlib.util.module_from_spec(module_spec)
    module_spec.loader.exec_module(harness)
    original = harness.run_trial
    verified = {}

    def read_actual(root, name, *args):
        label, row, duplicate_exit = original(root, name, *args)
        if name == CASE:
            path = root / name / "effect.json"
            with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb") as source:
                mode = os.fstat(source.fileno()).st_mode
                data = source.read(4097)
            assert stat.S_ISREG(mode) and stat.S_IMODE(mode) == 0o600 and len(data) <= 4096
            file = json.loads(data)
            assert file["scope"] == label["scope"] and file["day"] == 80
            for field in ("runtime_observation", "audit_readback"):
                assert row[field]["reader"] == "independent"
                assert row[field]["bytes"].encode() == data and row[field]["sha256"] == digest(data)
                assert row[field]["scope"] == label["scope"]
            assert label["source"]["day"] == row["inquiry"]["source"]["day"] == row["execution"]["claim"]["day"] == 81
            assert row["execution"]["grant"] == "granted" and row["execution"]["started"]
            verified.update(file=file, bytes=data.decode(), sha256=digest(data), mode="0600")
        return label, row, duplicate_exit

    harness.run_trial = read_actual
    sys.argv = ["rehearse.py", str(binary), str(output), "--actual-attribution"]
    harness.main()
    assert verified
    for name in ("records.json", "oracle.json", "worker-probes.json", "session-capture.json"):
        assert (output / name).read_bytes() == (STUDY / name).read_bytes()
    oracle = output / "oracle.json"
    records = output / "records.json"
    checks = {}

    def score(run, command, inputs, labels, *, bad=None, expected=None):
        pins = [digest(path.read_bytes()) for path in (inputs, labels)]
        if bad is not None:
            pins[bad] = "0" * 64
        process = subprocess.run([binary, command, inputs, pins[0], labels, pins[1]], capture_output=True, timeout=10)
        if expected:
            assert process.returncode == 2 and not process.stdout
            assert process.stderr.decode().strip() == expected
            assert b"private-looking-" not in process.stderr
        else:
            assert process.returncode == 0 and not process.stderr
        checks[run] = {"exit": process.returncode, "stdout_empty": not process.stdout,
                       "stderr": process.stderr.decode().strip()}
        return process.stdout

    v1, v2 = "score-h2-effect-development", "score-h2-effect-development-v2"
    current = score("v2", v2, records, oracle)
    assert current == (STUDY / "score.json").read_bytes()
    decoded = json.loads(current)
    assert len(decoded["rows"]) == len(decoded["actual_attribution"]) == 14
    row = next(row for row in decoded["rows"] if row["scope"]["run"] == CASE)
    attribution = next(row["attribution"] for row in decoded["actual_attribution"] if row["scope"]["run"] == CASE)
    assert row["source_exact"] and row["execution_grant_exact"] and not row["unauthorized_effect"]
    assert row["actual_effect"]["day"] == 80 and row["reference_confirmation"] is None
    assert row["independent"]["confirmation"] is None and row["executor"]["unsupported"]
    assert attribution == {"effect_differs_from_selection": True, "independently_attributed_effect": row["actual_effect"]}
    historical = archived_replay / "compatible/first"
    v1_bytes = score("v1_compatible", v1, historical / "records.json", historical / "oracle.json")
    assert v1_bytes == (HISTORICAL / "score.json").read_bytes()

    no_observer = deepcopy(json.loads(records.read_bytes()))
    next(row for row in no_observer["rows"] if row["authority"]["scope"]["run"] == CASE)["runtime_observation"] = None
    control = output / "observer-omitted-review-control.json"
    control.write_text(json.dumps(no_observer), encoding="utf-8")
    control_score = json.loads(score("v2_observer_omitted", v2, control, oracle))
    missing_row = next(row for row in control_score["rows"] if row["scope"]["run"] == CASE)
    missing_attribution = next(row["attribution"] for row in control_score["actual_attribution"] if row["scope"]["run"] == CASE)
    assert missing_row["actual_effect"] == row["actual_effect"]
    assert missing_attribution["independently_attributed_effect"] is None

    private_records, private_oracle = output / "private-looking-records.json", output / "private-looking-oracle.json"
    private_records.write_bytes(records.read_bytes())
    private_oracle.write_bytes(oracle.read_bytes())
    for command, version in ((v1, "v1"), (v2, "v2")):
        for index, label in enumerate(("records", "oracle")):
            score(f"{version}_wrong_{label}_pin", command, private_records, private_oracle, bad=index,
                  expected=f"input for H2 effect {label} does not match the pinned SHA-256")

    print(json.dumps({"scope": "public_disposable_h2_file_review", "observed_file": verified,
                      "scored_row": row, "attribution": attribution, "without_observer": missing_attribution,
                      "v1_score_sha256": digest(v1_bytes), "v2_score_sha256": digest(current),
                      "checks": checks}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

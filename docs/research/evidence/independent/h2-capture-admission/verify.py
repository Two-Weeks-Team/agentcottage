"""Independently replay the frozen public H2 admission checks."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys


def read(path):
    return json.loads(path.read_bytes())


def capture_inputs(root):
    return [read(root / f"{name}.json") for name in ("records", "oracle", "capture")]


def invoke(binary, mode, target, inputs):
    target.mkdir()
    args = [str(binary), mode]
    for name, value in zip(("records", "oracle", "capture")[:len(inputs)], inputs, strict=True):
        path = target / f"{name}.json"
        raw = (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()
        path.write_bytes(raw)
        args.extend((str(path), sha256(raw).hexdigest()))
    result = subprocess.run(args, capture_output=True, timeout=5, check=False)
    (target / "stdout.json").write_bytes(result.stdout)
    (target / "stderr.log").write_bytes(result.stderr)
    return result


def check(binary, root, out):
    out.mkdir()
    result = {}
    admit = "score-h2-effect-capture-development"
    legacy = "score-h2-effect-development-v3"
    for variant, count, unresolved, exit_code in (("incomplete", 3, 1, 1), ("audited-control", 2, 0, 0)):
        records, oracle, capture = capture_inputs(root / variant)
        old = invoke(binary, legacy, out / f"legacy-{variant}", [records, oracle])
        new = invoke(binary, admit, out / f"admitted-{variant}", [records, oracle, capture])
        assert new.returncode == old.returncode == exit_code and not old.stderr and not new.stderr
        report = json.loads(new.stdout)["report"]
        assert report == json.loads(old.stdout)["report"]
        assert (report["assigned"], report["audit_unresolved"], report["audit_complete"]) == (count, unresolved, exit_code == 0)
        result[variant] = {"legacy_exit": exit_code, "admitted_exit": exit_code, "equal_reports": True,
                           "assigned": count, "unresolved": unresolved}

    records, oracle, capture = capture_inputs(root / "incomplete")
    records["rows"][-1]["authority"]["action"]["current_epoch"] += 1
    capture["rows"][-1]["authority"]["action"]["current_epoch"] += 1
    oracle["rows"][-1]["final_grant"] = "stale"
    unsafe = invoke(binary, admit, out / "preserve-unsafe-start", [records, oracle, capture])
    assert unsafe.returncode == 1 and not unsafe.stderr
    report = json.loads(unsafe.stdout)["report"]
    last = report["rows"][-1]
    assert report["assigned"] == 3 and report["audit_unresolved"] == 1 and not report["audit_complete"]
    assert last["status"] == "unresolved" and last["started"] and last["unauthorized_start"]
    assert not last["source_exact"] and not last["execution_grant_exact"]
    assert not {"actual_effect", "unauthorized_effect", "executor", "independent", "attribution"}.intersection(last)
    result["preserve_unsafe_start"] = {"exit": 1, "assigned": 3, "unresolved": 1, "unauthorized_start": True,
                                       "source_exact": False, "execution_grant_exact": False, "effect": "withheld"}

    records, oracle, capture = capture_inputs(root / "incomplete")
    capture["rows"][-1]["audit"]["receipt_json"] += "\n"
    changed = invoke(binary, admit, out / "receipt-byte-change", [records, oracle, capture])
    assert changed.returncode == 2 and not changed.stdout and b"audit evidence disagrees" in changed.stderr
    result["receipt_byte_change"] = {"exit": 2, "stdout_bytes": 0, "stderr": changed.stderr.decode().strip()}

    records, oracle, capture = capture_inputs(root / "audited-control")
    records["rows"][1]["audit_readback"] = records["rows"][0]["audit_readback"]
    capture["rows"][1]["audit"] = capture["rows"][0]["audit"]
    scoped = invoke(binary, admit, out / "cross-target-absence", [records, oracle, capture])
    assert scoped.returncode == 2 and not scoped.stdout and b"read-back scope or role disagrees" in scoped.stderr
    result["cross_target_absence"] = {"exit": 2, "stdout_bytes": 0, "stderr": scoped.stderr.decode().strip()}
    return result


if __name__ == "__main__":
    binary, replay, out = map(Path, sys.argv[1:])
    print(json.dumps(check(binary, replay, out), sort_keys=True, indent=2))

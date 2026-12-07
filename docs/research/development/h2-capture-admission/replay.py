"""Exercise custody-pinned admission using the retained public H2 captures."""

import copy
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tarfile

AUDIT = Path("docs/research/development/h2-unresolved-audit/first.tar.gz")


def encoded(value):
    return (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()


def pin(data):
    return hashlib.sha256(data).hexdigest()


def source_inputs():
    with tarfile.open(AUDIT) as archive:
        files = {member.name.removeprefix("./"): member for member in archive if member.isfile()}
        def read(name):
            return json.load(archive.extractfile(files[name]))

        return (
            read("incomplete/records.json"), read("incomplete/oracle.json"),
            read("audited-control/records.json"), read("audited-control/oracle.json"),
            read("captures.json"),
        )


def capture_envelope(oracle, raw):
    by_run = {entry["name"]: entry for entry in raw}
    rows = []
    for assignment in oracle["rows"]:
        scope = assignment["scope"]
        observed = by_run[scope["run"]]
        processes = observed["processes"]
        audit = processes["audit"]
        rows.append({
            "scope": scope,
            "authority": {
                "scope": scope,
                "action": {"granted": True, "epoch": 4, "current_epoch": 4, "conflicting": False},
            },
            "inquiry_terminal_json": encoded(observed["inquiry"]["trace"]["finished"]).decode(),
            "execution": processes["execution"],
            "runtime": processes["runtime"],
            "audit": {
                "reader": "independent",
                "unresolved_reason": "observation_failed" if audit["exit"] else None,
                "receipt_json": encoded(audit).decode(),
            },
        })
    return {"schema": "agentcottage.h2.effect-capture-development.v1", "rows": rows}


def invoke(binary, directory, records, oracle, capture, expected, reason=None):
    directory.mkdir()
    command = "score-h2-effect-development-v3" if capture is None else "score-h2-effect-capture-development"
    args = [str(binary), command]
    parts = {"records": records, "oracle": oracle}
    if capture is not None:
        parts["capture"] = capture
    for name, item in parts.items():
        path = directory / f"{name}.json"
        data = encoded(item)
        path.write_bytes(data)
        args.extend((str(path), pin(data)))
    result = subprocess.run(args, capture_output=True, timeout=5, check=False)
    (directory / "stdout.json").write_bytes(result.stdout)
    (directory / "stderr.log").write_bytes(result.stderr)
    assert result.returncode == expected, (directory.name, result.returncode, result.stderr[:160])
    if reason is not None:
        assert not result.stdout and reason in result.stderr.decode()
        return {"exit": expected, "error": result.stderr.decode().strip()}
    assert not result.stderr
    return {"exit": expected, "score": json.loads(result.stdout)}


def main():
    binary, out = (Path(value).resolve() for value in sys.argv[1:])
    records, oracle, control, control_oracle, raw = source_inputs()
    capture = capture_envelope(oracle, raw)
    out.mkdir(parents=True)
    incomplete = invoke(binary, out / "incomplete", records, oracle, capture, 1)
    audited = invoke(
        binary, out / "audited-control", control, control_oracle, capture_envelope(control_oracle, raw), 0,
    )
    report = incomplete["score"]["report"]
    assert report["assigned"] == 3 and report["audit_unresolved"] == 1
    assert not report["audit_complete"]
    assert audited["score"]["report"]["audit_complete"]
    assert audited["score"]["report"]["assigned"] == 2
    assert incomplete["score"]["capture_sha256"] == pin(encoded(capture))

    attempt = copy.deepcopy(records)
    attempt["rows"][-1]["audit_readback"]["attempt_ref"] = "0" * 64
    legacy = invoke(binary, out / "legacy-changed-attempt", attempt, oracle, None, 1)
    assert legacy["score"]["report"]["rows"][-1]["attempt_ref"] == "0" * 64
    source = copy.deepcopy(records)
    source["rows"][-1]["inquiry"]["source"]["day"] = 81
    execution = copy.deepcopy(records)
    execution["rows"][-1]["execution"]["grant"] = "stale"
    authority = copy.deepcopy(records)
    authority["rows"][-1]["authority"]["action"]["current_epoch"] += 1
    disposition = copy.deepcopy(records)
    disposition["rows"][1]["audit_readback"]["status"] = "verified_write"
    runtime = copy.deepcopy(records)
    runtime["rows"][-1]["runtime_observation"] = None
    refusals = {
        label: invoke(binary, out / label, modified, oracle, capture, 2, error)
        for label, modified, error in (
            ("attempt", attempt, "audit evidence disagrees"),
            ("source", source, "inquiry decision disagrees"),
            ("execution", execution, "execution result disagrees"),
            ("authority", authority, "execution authority disagrees"),
            ("disposition", disposition, "audit evidence disagrees"),
            ("runtime", runtime, "runtime observation disagrees"),
        )
    }
    missing = dict(capture, rows=capture["rows"][:-1])
    duplicate = dict(capture, rows=capture["rows"] + capture["rows"][:1])
    refusals["missing"] = invoke(binary, out / "missing", records, oracle, missing, 2, "missing run capture")
    refusals["duplicate"] = invoke(binary, out / "duplicate", records, oracle, duplicate, 2, "duplicate run capture")
    (out / "summary.json").write_bytes(encoded({
        "scope": "public_development_h2_admission", "source_sha256": pin(AUDIT.read_bytes()),
        "incomplete": incomplete, "audited_control": audited, "legacy": legacy, "refusals": refusals,
    }))


if __name__ == "__main__":
    main()

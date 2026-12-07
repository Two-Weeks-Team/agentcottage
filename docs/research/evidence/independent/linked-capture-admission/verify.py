"""Cross-check the public linked report against separate admission commands."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys


def invoke(binary, out, mode, inputs):
    command = [str(binary), mode]
    for label, value in inputs:
        path = out / f"{mode}-{label}.json"
        raw = (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()
        path.write_bytes(raw)
        command.extend((str(path), sha256(raw).hexdigest()))
    run = subprocess.run(command, capture_output=True, timeout=5, check=False)
    (out / f"{mode}.stdout").write_bytes(run.stdout)
    (out / f"{mode}.stderr").write_bytes(run.stderr)
    return run


def check(binary, reference, plan_file, out):
    out.mkdir()
    expected = json.loads(plan_file.read_bytes())
    valid = reference / "valid"
    linked = json.loads((valid / "stdout.json").read_bytes())
    plan_bytes = (valid / "plan.json").read_bytes()
    observations_bytes = (valid / "observations.json").read_bytes()
    assert sha256(plan_bytes).hexdigest() == linked["plan_sha256"] == expected["prepared_plan_sha256"]
    assert sha256(observations_bytes).hexdigest() == linked["observations_sha256"] == expected["prepared_observations_sha256"]
    plan, observations = json.loads(plan_bytes), json.loads(observations_bytes)

    paths = {
        "h1": ("audit-h1-captured-root-proof-ledger-development", ("policy", "meter", "allocation", "basis", "capture"), 0),
        "h2": ("score-h2-effect-capture-development", ("records", "oracle", "capture"), 1),
    }
    for verdict, (mode, names, exit_code) in paths.items():
        standalone = invoke(binary, out, mode, [(name, observations[verdict][name]) for name in names])
        assert standalone.returncode == exit_code and standalone.stderr == b""
        assert json.loads(standalone.stdout)["report"] == linked[verdict]
    h1, h2 = linked["h1"], linked["h2"]
    summary = {"candidate_contacts": h1["arms"]["candidate"]["standalone_contacts"],
               "broadcast_contacts": h1["arms"]["schedule_broadcast"]["standalone_contacts"],
               "assigned": h2["assigned"], "starts": sum(r["started"] for r in h2["rows"]),
               "source_exact": sum(r["source_exact"] for r in h2["rows"]), "audit_unresolved": h2["audit_unresolved"]}
    assert summary == expected["expected"]

    plan["rows"][1]["scope"]["target"] = plan["rows"][0]["scope"]["target"]
    repinned = (json.dumps(plan, sort_keys=True, separators=(",", ":")) + "\n").encode()
    observations["plan_sha256"] = sha256(repinned).hexdigest()
    reused = invoke(binary, out, "score-h1-h2-linked-development", [("plan", plan), ("observations", observations)])
    assert reused.returncode == 2 and reused.stdout == b""
    assert b"linked assignments reuse an effect target" in reused.stderr
    return {"scope": "public two-arm linked development replay", "counts": summary,
            "separate_reports_match_linked": True, "standalone_exits": {"h1": 0, "h2": 1},
            "reused_target": {"exit": 2, "stdout_bytes": 0, "stderr": reused.stderr.decode().strip()}}


if __name__ == "__main__":
    executable, capture, contract, output = map(Path, sys.argv[1:])
    print(json.dumps(check(executable, capture, contract, output), sort_keys=True, indent=2))

"""Qualify the two Stage 1 development reports on one pinned snapshot."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile

COMMON = {
    "plan": "plan_sha256",
    "oracle": "oracle_sha256",
    "runs": "runs_sha256",
    "roster": "roster_sha256",
    "cost": "evidence_sha256",
    "scope": "transport_scope_sha256",
    "observations": "transport_observations_sha256",
    "source-scope": "source_scope_sha256",
    "broker": "broker_roster_sha256",
    "source": "source_observations_sha256",
}
CONDITION = {"inventory": "registry_inventory_sha256"}
JOINT = {
    "joint-plan": "joint_plan_sha256",
    "joint-roster": "joint_roster_sha256",
    "joint": "joint_observations_sha256",
}
FILES = (*COMMON, *CONDITION, *JOINT)
SHARED_REPORTS = ("coverage", "source", "submitted_ledger")
SCHEMAS = {
    "condition": "agentcottage.h1.condition-admitted-development.v1",
    "joint": "agentcottage.h1h2.crossed-joint-development.v1",
}
COMMANDS = {
    "condition": "score-h1-crossed-condition-admitted-development",
    "joint": "score-h1-h2-crossed-joint-development",
}


class QualificationError(ValueError):
    """The bytes supplied for a development qualification were not admissible."""


def digest(data):
    return sha256(data).hexdigest()


def bound(pins, body, kind):
    if not isinstance(body, dict) or body.get("schema") != SCHEMAS[kind]:
        return False
    if any(body.get(field) != pins[name] for name, field in COMMON.items()):
        return False
    if not all(isinstance(body.get(key), dict) for key in (*SHARED_REPORTS, kind)):
        return False
    if kind == "condition":
        return isinstance(body.get("report"), dict)
    return isinstance(body["joint"].get("effect_audit"), dict)


def unqualified(pins, body, kind):
    if body is None:
        return f"{kind}_child_rejected"
    if not bound(pins, body, kind):
        return f"{kind}_receipt_binding_invalid"
    return None


def combine(pins, condition, joint):
    condition_issue = unqualified(pins, condition, "condition")
    joint_issue = unqualified(pins, joint, "joint")
    problems = [issue for issue in (condition_issue, joint_issue) if issue]
    h1 = None
    h2 = None
    if not condition_issue:
        h1 = {key: condition[key] for key in (*SHARED_REPORTS, "condition", "report")}
    if not joint_issue:
        if h1 is not None and any(h1[key] != joint[key] for key in SHARED_REPORTS):
            problems.append("common_receipt_disagreement")
        else:
            h2 = joint["joint"]
    return {"problems": problems, "h1": h1, "h2": h2}


def load_pinned(path, pin, label):
    data = path.read_bytes()
    if digest(data) != pin:
        raise QualificationError(f"{label} digest mismatch")
    return data


def snapshot_inputs(root, binary, manifest, manifest_pin, snapshot):
    spec = json.loads(load_pinned(manifest, manifest_pin, "manifest"))
    if spec.get("schema") != "agentcottage.stage1.development-inputs.v1":
        raise QualificationError("wrong manifest schema")
    pins = spec["files"]
    if set(pins) != set(FILES):
        raise QualificationError("manifest needs all and only the declared input files")
    executable = snapshot / "development-research"
    executable.write_bytes(load_pinned(binary, spec["binary_sha256"], "executable"))
    executable.chmod(0o700)
    for name in FILES:
        filename = f"{name}.json"
        (snapshot / filename).write_bytes(load_pinned(root / filename, pins[name], name))
    return executable, spec


def invoke(executable, snapshot, pins, kind, extra, output):
    command = COMMANDS[kind]
    args = [str(executable), command]
    for name in (*COMMON, *extra):
        args.extend((str(snapshot / f"{name}.json"), pins[name]))
    try:
        result = subprocess.run(args, capture_output=True, check=False, cwd=snapshot, timeout=15)
        stdout, stderr, code = result.stdout, result.stderr, result.returncode
    except subprocess.TimeoutExpired as error:
        stdout, stderr, code = error.stdout or b"", error.stderr or b"", 124

    (output / f"{kind}.stdout.json").write_bytes(stdout)
    (output / f"{kind}.stderr.log").write_bytes(stderr)
    receipt = {"command": command, "exit": code, "stdout_sha256": digest(stdout),
               "stderr_sha256": digest(stderr)}
    if code not in (0, 1) or stderr:
        return None, receipt
    try:
        body = json.loads(stdout)
    except (ValueError, UnicodeDecodeError):
        return {}, receipt
    if not isinstance(body, dict) or any(body.get(field) != pins[name] for name, field in extra.items()):
        return {}, receipt
    return body, receipt


def qualify(binary, manifest, manifest_pin, inputs, output):
    with tempfile.TemporaryDirectory(prefix="agentcottage-stage1-qualification-") as directory:
        snapshot = Path(directory)
        executable, spec = snapshot_inputs(inputs, binary, manifest, manifest_pin, snapshot)
        pins = spec["files"]
        output.mkdir()
        condition, condition_receipt = invoke(executable, snapshot, pins, "condition", CONDITION, output)
        joint, joint_receipt = invoke(executable, snapshot, pins, "joint", JOINT, output)
        report = {
            "schema": "agentcottage.stage1.development-composed-receipt.v1",
            "scope": "development_only",
            "manifest_sha256": manifest_pin,
            "binary_sha256": spec["binary_sha256"],
            "children": {"condition": condition_receipt, "joint": joint_receipt},
            **combine(pins, condition, joint),
        }
        (output / "report.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("manifest_sha256")
    parser.add_argument("inputs", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    try:
        qualify(args.binary, args.manifest, args.manifest_sha256, args.inputs, args.output)
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f"development qualification refused: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())

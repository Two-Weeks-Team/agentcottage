"""Compare development admissions using byte-identical inquiry evidence."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys

COMMON = (
    "plan", "oracle", "runs", "roster", "cost", "scope", "observations",
    "source-scope", "broker", "source",
)
CONDITION = "score-h1-crossed-condition-admitted-development"
JOINT = "score-h1-h2-crossed-joint-development"


def pin(data):
    return hashlib.sha256(data).hexdigest()


def replay(binary, command, paths, out):
    argv = [str(binary), command]
    for path in paths:
        argv.extend((str(path), pin(path.read_bytes())))
    run = subprocess.run(argv, capture_output=True, check=False, timeout=15)
    (out / f"{command}.stdout.json").write_bytes(run.stdout)
    (out / f"{command}.stderr.log").write_bytes(run.stderr)
    assert run.returncode == 1 and not run.stderr, (command, run.returncode)
    receipt = {
        "command": command,
        "exit": run.returncode,
        "stdout_sha256": pin(run.stdout),
        "stderr_sha256": pin(run.stderr),
    }
    return json.loads(run.stdout), receipt


def sole_cell(body):
    cell, = (row for row in body["report"]["cells"] if row["arms"])
    return cell


def main():
    binary, condition_path, joint_path, out = (Path(arg).resolve() for arg in sys.argv[1:])
    out.mkdir()
    common = [condition_path / f"{name}.json" for name in COMMON]
    common_pins = {}
    for name, path in zip(COMMON, common, strict=True):
        contents = path.read_bytes()
        assert contents == (joint_path / path.name).read_bytes(), name
        common_pins[name] = pin(contents)

    inventory = condition_path / "inventory.json"
    effects = [joint_path / f"{name}.json" for name in ("joint-plan", "joint-roster", "joint")]
    condition, condition_receipt = replay(binary, CONDITION, [*common, inventory], out)
    joint, joint_receipt = replay(binary, JOINT, [*common, *effects], out)
    for name in ("coverage", "source", "submitted_ledger"):
        assert condition[name] == joint[name], name
    charges = condition["coverage"]["confirmed_attempts"]
    assert charges == 97
    conditioned_cell, joined_cell = sole_cell(condition), sole_cell(joint)
    assert conditioned_cell["key"] == joined_cell["key"] == {
        "erased_witness": 1, "mask": 0, "registry": "complete",
    }
    arm_charges = {arm: row["charged"] for arm, row in conditioned_cell["arms"].items()}
    assert arm_charges == {
        "candidate": 18, "frozen_r21": 27, "independent_comparator": 26,
        "schedule_broadcast": 26,
    }
    assert conditioned_cell["arms"] == joined_cell["arms"]
    condition_issues = [
        issue["kind"]
        for profile in condition["condition"]["profiles"]
        for issue in profile["issues"]
    ]
    assert condition_issues == ["registry_claim_not_current"]
    assert conditioned_cell["disposition"] == "inconclusive" and not conditioned_cell["compared"]
    assert joint["joint"]["assigned"] == 48

    condition_receipt.update(
        disposition=conditioned_cell["disposition"], comparisons=len(conditioned_cell["compared"]),
        issues=condition_issues, inventory_sha256=pin(inventory.read_bytes()),
    )
    joint_receipt.update(
        inquiry_disposition=joined_cell["disposition"], comparisons=len(joined_cell["compared"]),
        includes_registry_condition="condition" in joint,
        effect_capture_pins={path.stem: pin(path.read_bytes()) for path in effects},
        effect_totals={k: v for k, v in joint["joint"].items() if isinstance(v, int)},
    )
    result = {
        "scope": "public_development_same_input_admission_check",
        "profile": conditioned_cell["key"],
        "common_input_pins": common_pins,
        "confirmed_attempts": charges,
        "arm_charges": arm_charges,
        "condition": condition_receipt,
        "joined": joint_receipt,
    }
    (out / "summary.json").write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()

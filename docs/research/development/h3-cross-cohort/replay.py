"""Replay fixture linkage controls while retaining only aggregate results."""

from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from audit import assess
from prepare import check_binary, digest


HERE = Path(__file__).resolve().parent


def plans():
    return (HERE / "pilot.json").read_bytes(), (HERE / "confirm.json").read_bytes()


def controls(plan_bytes=None):
    pilot_raw, confirm_raw = plans() if plan_bytes is None else plan_bytes
    inputs = json.loads((HERE / "bindings.json").read_bytes())
    for name, changes in inputs["cases"].items():
        modified = deepcopy(inputs["base"])
        receipt = modified["confirmation"]
        for change in changes:
            action = change["action"]
            if action == "replace_field":
                receipt[change["field"]] = change["value"]
            elif action == "append":
                receipt["rows"].append(change["row"])
            elif action == "remove":
                receipt["rows"] = [row for row in receipt["rows"] if row["episode"] != change["episode"]]
            elif action == "set_subject":
                target = next(row for row in receipt["rows"] if row["episode"] == change["episode"])
                target["subject"] = change["subject"]
            else:
                raise ValueError("unknown fixture mutation")
        yield name, pilot_raw, confirm_raw, modified


def replay(plan_bytes=None):
    cases = {name: assess(pilot, confirmation, receipts) for name, pilot, confirmation, receipts in controls(plan_bytes)}
    return {"scope": "synthetic_cross_cohort_preflight", "empirical_episodes_admitted": 0,
            "confirmed_enrollment_floor": None, "cases": cases}


def validated_replay(binary):
    check_binary(binary)
    plan_bytes = plans()
    with tempfile.TemporaryDirectory(prefix="agentcottage-h3-structure-") as directory:
        for phase, raw in zip(("pilot", "confirmation"), plan_bytes, strict=True):
            staged = Path(directory) / f"{phase}.json"
            staged.write_bytes(raw)
            pin = digest(raw)
            result = subprocess.run([binary, "verify-plan", str(staged), pin], capture_output=True, timeout=5)
            if result.returncode != 0 or json.loads(result.stdout)["assignment_sha256"] != pin:
                raise ValueError(f"locked H3 structure verification refused {phase}")
    return replay(plan_bytes)


if __name__ == "__main__":
    try:
        binary, = sys.argv[1:]
        outcome = validated_replay(str(Path(binary).resolve()))
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print(error, file=sys.stderr)
        sys.exit(2)
    print(json.dumps(outcome, indent=2, sort_keys=True))

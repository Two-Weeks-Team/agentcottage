"""Replay fixture linkage controls while retaining only aggregate results."""

from copy import deepcopy
import json
from pathlib import Path

from audit import assess


HERE = Path(__file__).resolve().parent


def controls():
    pilot_raw = (HERE / "pilot.json").read_bytes()
    confirm_raw = (HERE / "confirm.json").read_bytes()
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


def replay():
    cases = {name: assess(pilot, confirmation, receipts) for name, pilot, confirmation, receipts in controls()}
    return {"scope": "synthetic_cross_cohort_preflight", "empirical_episodes_admitted": 0,
            "confirmed_enrollment_floor": None, "cases": cases}


if __name__ == "__main__":
    print(json.dumps(replay(), indent=2, sort_keys=True))

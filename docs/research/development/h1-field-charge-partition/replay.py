"""Run the frozen synthetic physical-charge partition controls."""

import argparse
from copy import deepcopy
from fractions import Fraction
import json
from pathlib import Path

from partition import ADDRESSED, assess


HERE = Path(__file__).resolve().parent


def capture_fixture(frame, case):
    cluster = frame["cluster"]
    records = []
    for arm in ("candidate", "broadcast"):
        for ordinal in range(frame[arm]):
            nonce = f"{arm}-{ordinal}"
            records.append({"id": nonce, "frame": frame["frame"], "cluster": cluster,
                            "beneficiaries": [arm], "endpoint": nonce, "outcome": "addressed"})
    for ordinal in range(frame["prep_slots"]):
        failed = ordinal == 0
        addressed = ordinal < case.get("prep_count", 8)
        arms = ["candidate", "broadcast"] if failed and case.get("shared") else ["candidate"]
        endpoint = "registry-inventory" if ordinal in (0, 8) else f"registry-{ordinal}"
        outcome = ("addressed_failed" if failed else "addressed") if addressed else "not_addressed"
        records.append({"id": f"prep-{ordinal}", "frame": frame["frame"], "cluster": None,
                        "beneficiaries": arms, "endpoint": endpoint, "outcome": outcome})
    return records


def submitted_copy(records, case, cluster):
    submitted = deepcopy(records)
    by_id = {row["id"]: row for row in submitted}
    prep, direct = by_id["prep-0"], by_id["candidate-0"]
    change = case.get("view_change")
    if change == "copy_prep_to_cluster":
        submitted.append({**prep, "cluster": cluster})
    elif change == "omit_two":
        submitted = [row for row in submitted if row["id"] not in ("prep-8", "prep-9")]
    elif change == "swap_prep_and_cluster":
        prep["cluster"], direct["cluster"] = direct["cluster"], prep["cluster"]
    elif change == "replace_id":
        direct.update(id="phantom")
    elif change == "remove_beneficiary":
        prep["beneficiaries"].remove("broadcast")
    elif change == "reverse_beneficiaries":
        prep["beneficiaries"].reverse()
    return submitted


def submitted_only_cost(frame, submitted):
    totals = {"candidate": 0, "broadcast": 0}
    for row in submitted:
        if row["outcome"] in ADDRESSED:
            weight = frame["population"] if row["cluster"] is not None else 1
            for arm in row["beneficiaries"]:
                totals[arm] += weight
    return str(1 - Fraction(totals["candidate"], totals["broadcast"]))


def run_case(fixture, case):
    frame = {**fixture, "candidate": case.get("candidate", fixture["candidate"])}
    records = capture_fixture(frame, case)
    submitted = submitted_copy(records, case, frame["cluster"])
    capture_rows = records + [deepcopy(records[0])] if case.get("capture_duplicate") else records
    audit = {"source": "exact", "grant": case.get("grant", "valid")}
    result = assess(frame, {"closed": case.get("closed", True), "records": capture_rows}, submitted, audit)
    return {**result, "submitted_only_point": submitted_only_cost(frame, submitted)}


def replay():
    fixture = json.loads((HERE / "fixture.json").read_bytes())
    results = {name: run_case(fixture, case) for name, case in fixture["cases"].items()}
    return {"scope": "synthetic_charge_partition", "observed_field_assignments": 0,
            "empirical_primary_credit": 0, "cases": results}


def inventory_replay():
    fixture = json.loads((HERE / "fixture.json").read_bytes())
    controls = json.loads((HERE / "inventory-controls.json").read_bytes())
    results = {}
    for name, control in controls["cases"].items():
        records = capture_fixture(fixture, fixture["cases"][control["frame_case"]])
        records = [record for record in records if record["id"] not in control.get("remove", [])]
        if "extra" in control:
            extra = control["extra"]
            records.append({"id": extra, "frame": fixture["frame"], "cluster": None,
                            "beneficiaries": ["candidate"], "endpoint": extra, "outcome": "addressed"})
        submitted = deepcopy(records)
        audit = {"source": "exact", "grant": "valid"}
        result = assess(fixture, {"closed": True, "records": records}, submitted, audit)
        results[name] = {**result, "submitted_only_point": submitted_only_cost(fixture, submitted)}
    return {"scope": "synthetic_preparation_slot_coverage", "observed_field_assignments": 0,
            "empirical_primary_credit": 0, "cases": results}


def support_replay():
    fixture = json.loads((HERE / "fixture.json").read_bytes())
    controls = json.loads((HERE / "support-controls.json").read_bytes())
    results = {}
    for name, control in controls["cases"].items():
        records = capture_fixture(fixture, fixture["cases"]["eight_closed"])
        records = [record for record in records if record["id"] != control.get("remove")]
        if "extra" in control:
            extra = control["extra"]
            records.append({"id": extra, "frame": fixture["frame"], "cluster": fixture["cluster"],
                            "beneficiaries": ["broadcast"], "endpoint": extra, "outcome": "addressed"})
        if "replace" in control:
            for record in records:
                if record["id"] == control["replace"]:
                    record["id"] = "rewritten-candidate-attempt"
        submitted = deepcopy(records)
        audit = {"source": control.get("source", "exact"), "grant": control.get("grant", "valid")}
        result = assess(fixture, {"closed": True, "records": records}, submitted, audit)
        results[name] = {**result, "submitted_only_point": submitted_only_cost(fixture, submitted)}
    return {"scope": "synthetic_fixed_cluster_support", "observed_field_assignments": 0,
            "empirical_primary_credit": 0, "cases": results}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    cases = parser.add_mutually_exclusive_group()
    cases.add_argument("--inventory", action="store_const", dest="case", const=inventory_replay,
                       help="Replay independent slot roster controls")
    cases.add_argument("--support", action="store_const", dest="case", const=support_replay,
                       help="Replay cluster cost support controls")
    parser.set_defaults(case=replay)
    args = parser.parse_args()
    print(json.dumps(args.case(), indent=2, sort_keys=True))

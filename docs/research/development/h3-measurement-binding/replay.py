"""Emit all fixture dispositions, with a pin for each replay input."""
import json

from audit import AuditError, audit
from cases import case_inputs, fixture, fixture_hash


def run_case(name, category):
    bundle, pins = case_inputs(name)
    row = {"case": name, "category": category, "input_sha256": fixture_hash(bundle), "pins": pins}
    try:
        row["report"] = audit(bundle, pins)
    except AuditError as error:
        row["bundle_error"] = str(error)
    return row


def replay():
    oracle = fixture("oracle")
    rows = [run_case("baseline", "favorable_binding_only")]
    rows.extend(run_case(name, expectation[0]) for name, expectation in oracle["cases"].items())
    rows.extend(run_case(name, "bundle_rejection") for name in oracle["bundle_failures"])
    return {"scope": "development_only", "cases": rows}


if __name__ == "__main__":
    print(json.dumps(replay(), indent=2, sort_keys=True))

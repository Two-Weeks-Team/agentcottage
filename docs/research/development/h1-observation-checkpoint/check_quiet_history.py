"""Record the limitation observed when the current ledger has no additional entries."""

import argparse
import json
from pathlib import Path

from checkpoint import assess
from replay import canonical, cost_views, digest, HERE, OBSERVER_PINS


def replay(root):
    scope = (HERE / "scope.json").read_bytes()
    inputs = OBSERVER_PINS.read_bytes()
    if digest(inputs) != json.loads(scope)["observer_input_pins_sha256"]:
        raise ValueError("pinned observer input index mismatch")
    bundle = json.loads(inputs)["authority"]["recorded"]
    evidence = json.loads((HERE / "receipts.json").read_bytes())["recorded_first"]
    raw, pin = canonical(evidence["first"]), evidence["first_expected_sha256"]
    directory = root / "complete"
    result = assess(scope, raw, pin, raw, pin, {digest(canonical(bundle)): "recorded"},
                    directory, bundle, cost_views(directory), {"source": "exact", "grant": "valid"},
                    require_current=True)
    return {
        "scope": "review_finding_about_disclosed_synthetic_current_history",
        "current_bytes_equal_first": True, "current_pin_equals_first": True, "additional_entries": 0,
        "confirmed_attempts": result["confirmed"],
        "first_candidate": result["first_candidate"], "current_candidate": result["current_candidate"],
        "admission": result["admission"], "issues": result["issues"],
        "proves_fresh_acquisition": False,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive_directory", type=Path)
    args = parser.parse_args()
    print(json.dumps(replay(args.archive_directory), sort_keys=True, indent=2))

"""Replay the separately pinned disclosed pending-boundary control."""

import argparse
import json
from pathlib import Path

from join import assess
from replay import view_from_meter


HERE = Path(__file__).resolve().parent


def replay_pending(root):
    control = json.loads((HERE / "pending-pin.json").read_bytes())
    source = root / "pending"
    rows = view_from_meter(source)
    result = assess(source, control["pins"], {"meter": rows, "cost": rows}, {"source": "exact", "grant": "valid"})
    actual = {name: result[name] for name in control["expected"]}
    if actual != control["expected"]:
        raise ValueError(f"pending observer boundary differs from literal oracle: {actual}")
    return {"scope": "disclosed_synthetic_pending_capture", "observed_field_assignments": 0,
            "empirical_primary_credit": 0, "case": result}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive_directory", type=Path)
    args = parser.parse_args()
    print(json.dumps(replay_pending(args.archive_directory), sort_keys=True, indent=2))

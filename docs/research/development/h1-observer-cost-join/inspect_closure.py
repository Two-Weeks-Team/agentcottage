"""Compare two already disclosed signed fixture closures under the same scope."""

import argparse
from hashlib import sha256
import json
from pathlib import Path


def load(path):
    return json.loads(path.read_bytes())


def streams(directory):
    return {item["stream"]["channel"]: item for item in load(directory / "observations.json")["streams"]}


def inspect(directory, archive):
    first, alternate = (directory / name for name in ("complete", "closed-empty-registry"))
    recorded, other = streams(first), streams(alternate)
    channels = {}
    for channel, row in recorded.items():
        current, changed = row["stream"], other[channel]["stream"]
        channels[channel] = {
            "signed_object_equal": row == other[channel],
            "common_open_window": current["opened_ms"] == changed["opened_ms"],
            "common_stop_window": current["stopped_ms"] == changed["stopped_ms"],
            "common_stop_ref": current["stop_ref"] == changed["stop_ref"],
            "closed_count_recorded": current["closing_index"],
            "closed_count_conditional_alternate": changed["closing_index"],
        }
    return {
        "scope": "exploratory_comparison_of_disclosed_signed_synthetic_alternatives",
        "archive_head": "dd5f82e028a369d8374ffcb0aab15e492ba923f5",
        "archive_sha256": sha256(archive.read_bytes()).hexdigest(),
        "common_files": {name: (first / name).read_bytes() == (alternate / name).read_bytes()
                         for name in ("plan.json", "roster.json", "scope.json")},
        "same_launch_assignments": load(first / "cost.json")["assignments"] == load(alternate / "cost.json")["assignments"],
        "channels": channels,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("extracted", type=Path)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    print(json.dumps(inspect(args.extracted, args.archive), sort_keys=True, indent=2))

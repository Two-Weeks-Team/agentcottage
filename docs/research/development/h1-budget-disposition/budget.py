"""Evaluate the fixed H1 development budget separately from source coverage."""

import argparse
import hashlib
import json
from pathlib import Path
import sys


BROADCAST_BASELINE = 26
REQUIRED_REDUCTION_PERCENT = 30
CONTACT_CAP = BROADCAST_BASELINE * (100 - REQUIRED_REDUCTION_PERCENT) // 100


def count(value, field):
    if type(value) is not int or value < 0:
        raise ValueError(f"{field} must be a nonnegative integer")
    return value


def assess(case):
    broadcast = case["broadcast"]
    candidate = case["candidate"]
    broadcast_coverage = broadcast["coverage"]
    baseline_count = broadcast["confirmed"]
    if broadcast_coverage == "unavailable":
        if baseline_count is not None:
            raise ValueError("unavailable broadcast cannot claim a confirmed total")
    elif broadcast_coverage in {"closed", "partial"}:
        count(baseline_count, "broadcast confirmed count")
    else:
        raise ValueError("invalid broadcast coverage")
    baseline_verified = broadcast_coverage == "closed" and baseline_count == BROADCAST_BASELINE

    candidate_coverage = candidate["coverage"]
    if candidate_coverage not in {"closed", "partial"}:
        raise ValueError("invalid candidate coverage")
    lower = count(candidate["confirmed"], "candidate confirmed count")
    additional = candidate["maximum_additional"]
    if additional is not None:
        count(additional, "candidate additional-contact bound")
    if candidate_coverage == "closed" and additional != 0:
        raise ValueError("closed candidate record has pending contacts")
    upper = lower + additional if additional is not None else None

    disposition = "inconclusive"
    if not baseline_verified:
        relation = "fixed_baseline_unverified"
    elif lower > CONTACT_CAP:
        relation = "above_cap"
        disposition = "rejected"
    elif upper is None:
        relation = "upper_unknown"
    elif upper > CONTACT_CAP:
        relation = "straddles_cap"
    else:
        relation = "at_or_below_cap"
        if candidate_coverage == "closed":
            disposition = "supported"

    return {
        "id": case["id"], "broadcast_confirmed": baseline_count, "broadcast_coverage": broadcast_coverage,
        "fixed_baseline_verified": baseline_verified, "candidate_lower": lower, "candidate_upper": upper,
        "candidate_coverage": candidate_coverage, "interval_relation": relation, "budget_disposition": disposition,
    }


def evaluate(path, pin):
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != pin:
        raise ValueError("fixture pin mismatch")
    fixture = json.loads(raw)
    cases = fixture["cases"]
    if fixture["schema"] != "agentcottage.h1-budget-disposition-fixture.v1" or not isinstance(cases, list):
        raise ValueError("invalid budget fixture")
    identities = set()
    judgments = []
    for case in cases:
        identity = case["id"]
        if not isinstance(identity, str) or not identity or identity.strip() != identity:
            raise ValueError("invalid profile identifier")
        if identity in identities:
            raise ValueError("duplicate budget profile")
        identities.add(identity)
        judgments.append(assess(case))
    return {
        "scope": "H1 development fixture budget only", "fixture_sha256": pin,
        "fixed_broadcast_baseline": BROADCAST_BASELINE,
        "required_reduction_percent": REQUIRED_REDUCTION_PERCENT,
        "contact_cap": CONTACT_CAP, "cases": judgments,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture", type=Path)
    parser.add_argument("fixture_sha256")
    args = parser.parse_args()
    try:
        report = evaluate(args.fixture, args.fixture_sha256)
    except (OSError, KeyError, TypeError, ValueError) as error:
        print(f"budget fixture refused: {error}", file=sys.stderr)
        return 2
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())

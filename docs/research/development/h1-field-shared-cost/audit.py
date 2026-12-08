"""Combine stable cluster traffic with a separate synthetic preparation census."""

from collections import defaultdict
from fractions import Fraction
import importlib.util
from pathlib import Path


SAMPLING_PATH = Path(__file__).resolve().parent.parent / "h1-field-sampling/sampling.py"
SAMPLING_SPEC = importlib.util.spec_from_file_location("field_sampling", SAMPLING_PATH)
SAMPLING = importlib.util.module_from_spec(SAMPLING_SPEC)
SAMPLING_SPEC.loader.exec_module(SAMPLING)


def same_beneficiaries(submitted, frozen):
    return (isinstance(submitted, list) and len(submitted) == len(frozen)
            and all(isinstance(arm, str) for arm in submitted) and set(submitted) == set(frozen))


def preparation(design, observed):
    slots = design["slots"]
    by_slot = defaultdict(list)
    issues = set()
    for record in observed["records"]:
        if record.get("slot") in slots:
            by_slot[record["slot"]].append(record)
        else:
            issues.add("unexpected_slot")

    bounds = {arm: [0, 0] for arm in SAMPLING.ARMS}
    physical = unresolved = 0
    for slot, beneficiaries in slots.items():
        records = by_slot[slot]
        if len(records) > 1:
            issues.add("duplicate_slot")
        outcome = None
        if len(records) == 1:
            record = records[0]
            if (record.get("frame_id") != design["frame_id"] or not same_beneficiaries(record.get("beneficiaries"), beneficiaries)
                    or record.get("outcome") not in ("addressed", "addressed_failed", "not_addressed")):
                issues.add("scope_or_allocation_mismatch")
            else:
                outcome = record["outcome"]
        charged = outcome in ("addressed", "addressed_failed")
        physical += charged
        unresolved += outcome is None
        for arm in beneficiaries:
            bounds[arm][0] += charged
            bounds[arm][1] += charged or outcome is None

    if observed["closed"] is not True:
        issues.add("frame_closure_unverified")
    if observed["basis"] != "fixed_frame":
        issues.add("sample_dependent_basis")
    if issues & {"frame_closure_unverified", "sample_dependent_basis", "unexpected_slot"}:
        for interval in bounds.values():
            interval[1] = None
    return bounds, physical, unresolved, sorted(issues)


def assess(strata, rows, design, observed):
    cluster = SAMPLING.assess(strata, rows)
    overhead, physical, unresolved, issues = preparation(design, observed)
    costs, points = {}, {}
    for arm in SAMPLING.ARMS:
        total = cluster["totals"][arm]
        sampled_low, sampled_high = total["bounds"]
        low, high = overhead[arm]
        costs[arm] = [sampled_low + low, SAMPLING.add_upper(sampled_high, high)]
        points[arm] = str(Fraction(total["point"]) + low) if total["point"] is not None and low == high else None
    margin = SAMPLING.FIXED_TRAFFIC.assess({"frame": "1"}, {"frame": costs})
    traffic = margin["traffic"] if cluster["traffic"] != "sample_support_unverified" else "sample_support_unverified"
    safety = cluster["audit"]
    decision = "inconclusive"
    if safety["source_losses"] or safety["grant_violations"]:
        decision = "misses"
    elif not issues and traffic == "misses":
        decision = "misses"
    elif not issues and traffic == "meets" and not (safety["source_unresolved"] or safety["grant_unresolved"]):
        decision = "meets"

    candidate, broadcast = points["candidate"], points["broadcast"]
    savings = str(1 - Fraction(candidate) / Fraction(broadcast)) if candidate is not None and broadcast not in (None, "0") else None
    return {**costs, "preparation_bounds": overhead, "physical_confirmed": physical, "unresolved_slots": unresolved,
            "traffic": traffic, "decision": decision, "weighted_cluster_totals": cluster["totals"], "cluster_audit": safety,
            "frame_point_totals": points, "point_savings": savings, "issues": issues}

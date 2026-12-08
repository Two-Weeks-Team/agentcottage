"""Admit a synthetic cost view after exact physical-charge reconciliation."""

from collections import Counter
import importlib.util
from pathlib import Path


SHARED_COST_PATH = Path(__file__).resolve().parent.parent / "h1-field-shared-cost/audit.py"
SHARED_COST_SPEC = importlib.util.spec_from_file_location("field_shared_cost", SHARED_COST_PATH)
SHARED_COST = importlib.util.module_from_spec(SHARED_COST_SPEC)
SHARED_COST_SPEC.loader.exec_module(SHARED_COST)

ARMS = ("candidate", "broadcast")
ADDRESSED = {"addressed", "addressed_failed"}


def index(records):
    by_id = {}
    repeated = set()
    for record in records:
        attempt = record["id"]
        if attempt in by_id:
            repeated.add(attempt)
        by_id[attempt] = record
    return by_id, repeated


def same_row(observed, submitted):
    keys = ("frame", "cluster", "endpoint", "outcome")
    return (all(observed[key] == submitted.get(key) for key in keys)
            and SHARED_COST.same_beneficiaries(submitted.get("beneficiaries"), observed["beneficiaries"]))


def trusted_shape(frame, record):
    arms = record["beneficiaries"]
    cluster = record["cluster"]
    return (record["frame"] == frame["frame"]
            and cluster in (None, frame["cluster"])
            and record["outcome"] in ADDRESSED | {"not_addressed"}
            and len(arms) == len(set(arms)) and set(arms) <= set(ARMS)
            and (bool(arms) if cluster is None else len(arms) == 1))


def reconcile(frame, capture, submitted):
    metered, repeated_capture = index(capture["records"])
    projected, repeated_submission = index(submitted)
    issues = set()
    if capture["closed"] is not True:
        issues.add("capture_open")
    if repeated_capture:
        issues.add("duplicate_capture")
    if repeated_submission:
        issues.add("duplicate_submission")
    if metered.keys() - projected.keys():
        issues.add("missing_submission")
    if projected.keys() - metered.keys():
        issues.add("phantom_submission")
    if any(not trusted_shape(frame, record) for record in capture["records"]):
        issues.add("capture_scope_mismatch")
    assigned_slots = {f"prep-{ordinal}" for ordinal in range(frame["prep_slots"])}
    captured_slots = {row["id"] for row in capture["records"] if row["cluster"] is None}
    if captured_slots != assigned_slots:
        issues.add("capture_inventory_mismatch")
    unique_matches = (metered.keys() & projected.keys()) - repeated_capture - repeated_submission
    if any(not same_row(metered[key], projected[key]) for key in unique_matches):
        issues.add("allocation_mismatch")

    # Keep each independently captured physical attempt visible even on refusal.
    physical = len({record["id"] for record in capture["records"] if record["outcome"] in ADDRESSED})
    return sorted(issues), physical


def cluster_contacts(frame, records):
    return Counter(
        row["beneficiaries"][0] for row in records
        if row["cluster"] == frame["cluster"] and row["outcome"] in ADDRESSED
    )


def apply_accounting(frame, records, audit, route_totals):
    preparation = [row for row in records if row["cluster"] is None]
    sample = frame["cluster"]
    strata = [{
        "id": frame["frame"],
        "population_size": frame["population"],
        "sample": [sample],
        "support": {arm: [frame[arm]] * 2 for arm in ARMS},
    }]
    rows = {sample: {**audit, **{arm: [route_totals[arm]] * 2 for arm in ARMS}}}
    design = {
        "frame_id": frame["frame"],
        "slots": {row["id"]: row["beneficiaries"] for row in preparation},
    }
    observed = {
        "basis": "fixed_frame",
        "closed": True,
        "records": [
            {"frame_id": row["frame"], "slot": row["id"], "beneficiaries": row["beneficiaries"],
             "outcome": row["outcome"]}
            for row in preparation
        ],
    }
    return SHARED_COST.assess(strata, rows, design, observed)


def assess(frame, capture, submitted, audit):
    issues, physical = reconcile(frame, capture, submitted)
    if not issues:
        route_totals = cluster_contacts(frame, capture["records"])
        if any(route_totals[arm] != frame[arm] for arm in ARMS):
            issues = ["sample_cost_outside_support"]
    result = {"physical_charges": physical, "issues": issues, **audit}
    if issues:
        return {
            **result, "traffic": "unverified_partition",
            "decision": "misses" if audit["source"] == "loss" or audit["grant"] == "violation" else "inconclusive",
            "candidate_point": None, "broadcast_point": None, "savings": None,
        }

    costs = apply_accounting(frame, capture["records"], audit, route_totals)
    return {**result, "traffic": costs["traffic"], "decision": costs["decision"],
            "candidate_point": costs["frame_point_totals"]["candidate"],
            "broadcast_point": costs["frame_point_totals"]["broadcast"], "savings": costs["point_savings"]}

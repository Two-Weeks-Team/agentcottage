"""Replay published synthetic H3 authorization controls after locked structure verification."""

import argparse
from copy import deepcopy
from pathlib import Path
import json

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from admit import assess, canonical, checked_structure, digest


HERE = Path(__file__).resolve().parent


def sign(role, commitment, body, frozen_at, phase="feasibility", corrupt=False):
    key = Ed25519PrivateKey.from_private_bytes(bytes.fromhex(
        digest(f"AgentCottage H3 pilot disclosed fixture key/{role}".encode())
    ))
    statement = {
        "domain": "agentcottage.development.h3-pilot-admission.v1",
        "role": role,
        "plan_sha256": commitment["plan_sha256"],
        "cohort_id": commitment["authority"]["cohort_id"],
        "phase": phase,
        "frozen_at_ms": frozen_at,
        "body": body,
    }
    signature = key.sign(canonical(statement)).hex()
    if corrupt:
        signature = ("0" if signature[0] != "0" else "1") + signature[1:]
    return canonical({"statement": statement, "signature": signature})


def plan_bindings(plan):
    return {key: plan[key] for key in ("roster_commitment_ref", "assignment_commitment_ref", "rules_ref", "cost_basis_ref")}


def fixture_bodies(plan):
    rows = []
    for block in plan["blocks"]:
        for episode in block["episodes"]:
            rows.append({
                "episode": episode["id"], "operator": episode["operator_id"],
                "subject": f"synthetic-subject-{len(rows) + 1}",
                "consent_ref": episode["consent_ref"], "authority_ref": episode["authority_ref"],
                "qualification_ref": episode["qualification_ref"],
                "valid_from_ms": block["window_start_unix_ms"] - 1000,
                "valid_until_ms": block["window_end_unix_ms"] + 1000, "withdrawn_at_ms": None,
            })
    first = min(block["window_start_unix_ms"] for block in plan["blocks"])
    last = max(block["window_end_unix_ms"] for block in plan["blocks"])
    all_episodes = [episode for block in plan["blocks"] for episode in block["episodes"]]
    envelope = {
        "window_start_ms": first, "window_end_ms": last,
        "max_total_active_ms": sum(episode["active_bound_ms"] for episode in all_episodes),
        "max_total_cost_minor": sum(episode["cost_bound_minor"] for episode in all_episodes),
        "history": plan["common_history"], "currency": plan["currency"],
        "evaluation_scope_ref": "synthetic-blinded-evaluation-assignment",
        "time_scope_ref": "synthetic-independent-measurement",
        "cost_scope_ref": "synthetic-independent-ledger",
        "coordinator_alias": plan["coordinator_id"],
        "roles": {"coordinator": "synthetic-coordinator-subject", "evaluator": "synthetic-evaluator-subject",
                  "recorder": "synthetic-measurement-subject"},
        "commitments": plan_bindings(plan),
    }
    return rows, envelope, first


def mutations(rows, envelope, case):
    rows, envelope = deepcopy(rows), deepcopy(envelope)
    if case.get("omit_enrollment"):
        rows.pop()
    if case.get("duplicate_subject"):
        rows[1]["subject"] = rows[0]["subject"]
    if case.get("wrong_qualification"):
        rows[0]["qualification_ref"] = "other-fixture-qualification"
    if case.get("early_expiry"):
        rows[0]["valid_until_ms"] = rows[0]["valid_from_ms"] + 2000
    if case.get("withdrawal"):
        rows[0]["withdrawn_at_ms"] = rows[0]["valid_from_ms"]
    if case.get("missing_qualification"):
        del rows[0]["qualification_ref"]
    if case.get("missing_validity"):
        del rows[0]["valid_until_ms"]
    if case.get("wrong_operator"):
        rows[0]["operator"] = "different-synthetic-operator"
    if case.get("evaluator_coordinator"):
        envelope["roles"]["evaluator"] = envelope["roles"]["coordinator"]
    if case.get("measurement_operator"):
        envelope["roles"]["recorder"] = rows[0]["subject"]
    if case.get("wrong_history"):
        envelope["history"]["snapshot_sha256"] = "0" * 64
    if case.get("narrow_budget"):
        envelope["max_total_cost_minor"] -= 1
    if case.get("narrow_window"):
        envelope["window_end_ms"] -= 1
    if case.get("missing_cost_reference"):
        del envelope["cost_scope_ref"]
    return rows, envelope


def replay(binary, fixture, binding=False, withdrawal=False, timestamp=False):
    pins = json.loads((HERE / "pins.json").read_bytes())
    plan_bytes = fixture.read_bytes()
    validated = checked_structure(binary, plan_bytes, pins)
    plan = json.loads(plan_bytes)
    rows, envelope, first_at = fixture_bodies(plan)
    results, receipts = {}, {}
    oracle = "binding-oracle.json" if binding else "oracle.json"
    if withdrawal:
        oracle = "withdrawal-oracle.json"
    if timestamp:
        oracle = "timestamp-oracle.json"
    namespace = pins["authority"]["subject_namespace"]
    for name, case in json.loads((HERE / oracle).read_bytes())["cases"].items():
        modified_roster, modified_scope = mutations(rows, envelope, case)
        if "withdrawal_time" in case:
            tick = case["withdrawal_time"]
            if tick == "window_end":
                tick = plan["blocks"][0]["window_end_unix_ms"]
            modified_roster[0]["withdrawn_at_ms"] = tick
        if case.get("missing_withdrawal_disposition"):
            del modified_roster[0]["withdrawn_at_ms"]
        roster = {"rows": modified_roster, "subject_namespace": "other-namespace" if case.get("enrollment_namespace_wrong") else namespace}
        modified_scope["subject_namespace"] = "other-namespace" if case.get("scope_namespace_wrong") else namespace
        enrollment = sign("enrollment_steward", pins, roster, first_at - 1,
                          corrupt=case.get("bad_signature", False))
        scope = sign("scope_approver", pins, modified_scope, first_at if case.get("late_scope") else first_at - 1,
                     phase="confirmation" if case.get("wrong_phase") else "feasibility")
        results[name] = assess(plan_bytes, validated, pins, enrollment, scope)
        receipts[name] = {"enrollment": json.loads(enrollment), "scope": json.loads(scope)}
    label = "synthetic_h3_subject_linkage_preflight" if binding else "synthetic_h3_pilot_pre_admission"
    if withdrawal:
        label = "synthetic_h3_independent_withdrawal_retention"
    if timestamp:
        label = "synthetic_h3_withdrawal_timestamp_domain"
    return {"scope": label, "locked_structure": validated,
            "empirical_episodes_admitted": 0, "real_starts_requested": 0, "cases": results}, receipts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("fixture", type=Path)
    parser.add_argument("--receipts", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--binding", action="store_true", help="Replay the subject linkage and withdrawal encoding controls")
    mode.add_argument("--withdrawal", action="store_true", help="Replay the independent withdrawal evidence controls")
    mode.add_argument("--timestamp", action="store_true", help="Replay withdrawal clock-domain controls")
    args = parser.parse_args()
    report, signed = replay(args.binary, args.fixture, binding=args.binding, withdrawal=args.withdrawal, timestamp=args.timestamp)
    if args.receipts:
        args.receipts.write_text(json.dumps(signed, sort_keys=True, indent=2) + "\n")
    print(json.dumps(report, sort_keys=True, indent=2))

"""Project a secondary H2 confirmation contrast from already admitted rows."""

import json


RETAINED = (
    "source_exact", "execution_grant_exact", "started", "attribution_exact",
    "unauthorized_start", "unauthorized_effect", "start_on_source_hold", "effect_on_source_hold",
)


def comparison(confirmation, reference):
    error = confirmation != reference
    return {"exact_error": error, "unsupported": error and confirmation is not None,
            "missed": error and reference is not None}


def relative_effect(effect, own):
    if effect is None:
        return None
    return {"own_target": effect["target"] == own["target"], "day": effect["day"]}


def runtime_input(observation, scope, audit):
    if observation is None:
        return {"status": "no_record"}
    data = observation["bytes"]
    matches = {field: observation["scope"][field] == scope[field] for field in ("case", "run", "target")}
    return {"status": "reported_absence" if data is None else "reported_write",
            "reader": observation["reader"], "matches_scope": matches,
            "day": None if data is None else json.loads(data)["day"],
            "matches_audit_bytes": observation["sha256"] == audit.get("reading", {}).get("sha256")}


def project_record(record, label, row):
    scope = record["authority"]["scope"]
    assert scope == label["scope"] == row["scope"]
    audit = record["audit_readback"]
    assert audit["status"] == row["status"]
    executor = record["execution"]
    output = {"run": scope["run"], "root": row["root"], "arm": row["arm"], "audit_status": row["status"],
              "retained": {field: row.get(field) for field in RETAINED}, "same_record": None}
    if row["status"] == "unresolved":
        return output

    reference = row["reference_confirmation"]
    independent = comparison(row["independent"]["confirmation"], reference)
    assert all(independent[key] == row["independent"][key] for key in independent)
    raw_executor = comparison(executor["claim"], reference)
    legacy = {key: row["executor"][key] for key in raw_executor} if "executor" in row else None
    if row["arm"] == "executor_claim" and legacy is not None:
        assert raw_executor == legacy
    return {**output, "audited_effect": relative_effect(row["actual_effect"], scope),
            "runtime_expected": label["expect_scoped_runtime_observation"],
            "runtime_input": runtime_input(record["runtime_observation"], scope, audit),
            "raw_claim": relative_effect(executor["claim"], scope), "reference": relative_effect(reference, scope),
            "action_state": {"assigned_source": label["source"], "assigned_grant": label["final_grant"],
                             "action": record["authority"]["action"],
                             "source": record["inquiry"]["source"], "inquiry_grant": record["inquiry"]["grant"],
                             "execution_grant": executor["grant"], "started": executor["started"]},
            "same_record": {"independent": independent, "raw_executor": raw_executor},
            "legacy_executor_projection": legacy}


def compare_pair(schedule, executor):
    assert schedule["root"] == executor["root"]
    if any(row["same_record"] is None for row in (schedule, executor)):
        return {"matched": False, "reasons": ["audit_unresolved"]}
    reasons = [key for key in ("audit_status", "audited_effect", "runtime_expected", "runtime_input", "raw_claim",
                               "action_state", "reference") if schedule[key] != executor[key]]
    return {"matched": not reasons, "reasons": reasons}

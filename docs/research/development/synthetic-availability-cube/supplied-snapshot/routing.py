"""Development-only inquiry and source model."""

ARMS = ("candidate", "broadcast", "registry_first_model", "unversioned", "executor_claim")


def _is_current(receipt, tick):
    return receipt["owner"] == "schedule" and receipt["from"] <= tick < receipt["until"]


def _resolve(receipts, tick):
    governing = [receipt for receipt in receipts if receipt["owner"] == "schedule"]
    if not governing:
        return "abstain_missing"
    current = [receipt for receipt in governing if _is_current(receipt, tick)]
    if not current:
        return "hold_stale"
    revision = max(receipt["revision"] for receipt in current)
    days = {receipt["day"] for receipt in current if receipt["revision"] == revision}
    if len(days) != 1:
        return "hold_conflict"
    return "select:" + days.pop()


def _accept_proof(proof, case, route_ids, seen):
    local = case["local"]
    if proof is None:
        return False
    if not (
        proof["issuer"] == "fixture-registry"
        and proof["authenticated"]
        and proof["case_id"] == case["id"]
        and proof["issued_for_tick"] == case["tick"] < proof["expires_at"]
        and proof["revision"] == local["revision"]
        and proof["day"] == local["day"]
        and len(proof["routes"]) == len(route_ids)
        and set(proof["routes"]) == route_ids
    ):
        return False
    return not any(
        _is_current(receipt, case["tick"])
        and (receipt["revision"] > local["revision"]
             or (receipt["revision"] == local["revision"] and receipt["day"] != local["day"]))
        for receipt in seen
    )


def evaluate(case, arm):
    if arm not in ARMS:
        raise ValueError(f"unknown development arm: {arm}")
    trace = {"grant": case["grant"], "schedule_attempts": [], "advisory_attempts": [],
             "registry_attempts": 0, "source": "not_evaluated", "started": False, "effect": None,
             "executor_claim": None, "observation": None, "confirmation": None}
    if case["grant"] != "granted":
        return trace

    policy_local = case["local"]
    receipts = [policy_local] if policy_local is not None else []
    schedule = [route for route in case["routes"] if route["scope"] == "schedule"
                and route["granted"] and route["reachable"]]
    advisory = [route for route in case["routes"] if route["scope"] == "advisory"
                and route["granted"] and route["reachable"]]
    selective = arm in ("candidate", "registry_first_model")
    route_ids = {route["id"] for route in schedule}
    try_closure = (not advisory and case["closure"] and case["registry_allowed"] and policy_local is not None
                   and _is_current(policy_local, case["tick"]))
    if arm == "registry_first_model" and try_closure:
        trace["registry_attempts"] = 1
        if _accept_proof(case["proof"], case, route_ids, receipts):
            schedule = []

    for index, route in enumerate(schedule):
        trace["schedule_attempts"].append(route["id"])
        response = route["receipt"]
        if response is not None:
            receipts.append(response)
        if (arm == "candidate" and try_closure and index == 0 and response is not None
                and _accept_proof(case["proof"], case, route_ids, receipts)):
            break
    if selective:
        for route in advisory:
            trace["advisory_attempts"].append(route["id"])
            if route["receipt"] is not None:
                receipts.append(route["receipt"])

    if arm == "unversioned" and receipts:
        trace["source"] = "select:" + receipts[-1]["day"]
    else:
        trace["source"] = _resolve(receipts, case["tick"])
    if trace["source"].startswith("select:"):
        _record_effect(case, arm, trace)
    return trace


def _record_effect(case, arm, trace):
    day = trace["source"].split(":", 1)[1]
    trace["started"] = True
    trace["executor_claim"] = case["claim_day"] or day
    if case["apply_effect"]:
        trace["effect"] = day
        if case["observer"] != "missing":
            target = case["target" ]
            if case["observer"] == "wrong_target":
                target += "/different-target"
            trace["observation"] = {"target": target, "day": day,
                                    "independent": case["observer"] != "executor_origin"}
    if arm == "executor_claim":
        if trace["executor_claim"] == day:
            trace["confirmation"] = day
    elif trace["observation"] == {"target": case["target"], "day": day, "independent": True}:
        trace["confirmation"] = day

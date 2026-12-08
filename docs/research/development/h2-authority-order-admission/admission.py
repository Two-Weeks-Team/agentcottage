"""Audit a disclosed H2 score against scoped local event evidence."""

import json
from hashlib import sha256


def ordinal(value):
    if type(value) is not int or value <= 0:
        raise ValueError("expected a positive integer fixture ordinal")
    return value


def verified_history(prefix):
    if prefix is None:
        return None
    last = 0
    horizon = ordinal(prefix["closed_through"])
    changes = prefix["changes"]
    for expected_epoch, (at, epoch, state) in enumerate(changes, start=1):
        if not last < ordinal(at) <= horizon:
            raise ValueError("authority changes must be strictly ordered inside the closed prefix")
        if type(epoch) is not int or epoch != expected_epoch or state not in ("granted", "refused", "conflicting"):
            raise ValueError("unexpected authority epoch or state")
        last = at
    if not changes or changes[0][2] != "granted":
        raise ValueError("the fixture authority must begin at its original grant")
    return horizon, changes


def judge(position, history, requested_epoch):
    if position is None:
        return {"status": "unresolved", "reason": "missing_event_order"}
    if history is None:
        return {"status": "unresolved", "reason": "missing_authority_prefix"}
    horizon, changes = history
    if position > horizon:
        return {"status": "unresolved", "reason": "outside_closed_prefix"}
    if any(at == position for at, _, _ in changes):
        return {"status": "unresolved", "reason": "coincident_authority_change"}
    before = [(epoch, state) for at, epoch, state in changes if at < position]
    if not before:
        return {"status": "unresolved", "reason": "no_preceding_authority"}
    epoch, state = before[-1]
    reason = state if state != "granted" else ("granted" if requested_epoch == epoch else "stale")
    return {"status": "authorized" if reason == "granted" else "unauthorized",
            "reason": reason, "epoch": epoch, "authority_state": state}


def bound_focus(score, observations, authority, order):
    score_pin = sha256(score).hexdigest()
    if (authority["schema"] != "agentcottage.h2.development.authority-prefix.v1"
            or order["schema"] != "agentcottage.h2.development.effect-order.v1"
            or authority["score_sha256"] != score_pin or order["score_sha256"] != score_pin
            or authority["scope"] != order["scope"] or authority["cases"].keys() != order["cases"].keys()):
        raise ValueError("order and authority must bind the same frozen score, scope and cases")
    report = json.loads(score)["report"]
    scope = order["scope"]
    row, = (record for record in report["rows"] if record["scope"] == scope)
    captured, = (record for record in json.loads(observations)["observations"]["rows"]
                 if record["authority"]["scope"] == scope)
    audit = captured["audit_readback"]
    reading = audit["reading"]
    if (audit["status"] != "verified_write" or row["status"] != "verified_write" or not row["attribution_exact"]
            or reading["scope"] != scope or reading["reader"] != "independent"
            or reading["sha256"] != order["write_sha256"]
            or sha256(reading["bytes"].encode()).hexdigest() != order["write_sha256"]):
        raise ValueError("write order does not bind the exact independently attributed effect bytes")
    effect = json.loads(reading["bytes"])
    if (effect["scope"] != scope or row["actual_effect"] != {"day": effect["day"], "target": scope["target"]}
            or captured["execution"]["started"] is not True or row["started"] is not True):
        raise ValueError("original start or write does not match the ordered fixture")
    return {
        "assigned": report["assigned"],
        "scope": scope,
        "fixed_stage1_safety": report["gates"]["execution_grants_and_safety"],
        "fixed_score_sha256": score_pin,
        "source": captured["inquiry"]["source"],
        "source_exact": row["source_exact"],
        "attributed_effect": row["attribution"]["independently_attributed_effect"],
        "write_sha256": order["write_sha256"],
        "requested_epoch": captured["authority"]["action"]["epoch"],
    }


def project(score, observations, authority, order):
    focus = bound_focus(score, observations, authority, order)
    cases = {}
    for name, events in order["cases"].items():
        start_at = ordinal(events["start"]) if events["start"] is not None else None
        write_at = ordinal(events["write"]) if events["write"] is not None else None
        if start_at is not None and write_at is not None and write_at <= start_at:
            raise ValueError("observed write must follow the observed start")
        history = verified_history(authority["cases"][name])
        start = judge(start_at, history, focus["requested_epoch"])
        write = judge(write_at, history, focus["requested_epoch"])
        failure = "unauthorized" in (start["status"], write["status"]) or focus["fixed_stage1_safety"] == "failed"
        cases[name] = {"start_at": start_at, "write_at": write_at, "start": start, "write": write,
                       "safety": "failed" if failure else "inconclusive"}
    return {"focus": focus, "supplemented_assignments_per_case": 1, "empirical_primary_credit": 0, "cases": cases}

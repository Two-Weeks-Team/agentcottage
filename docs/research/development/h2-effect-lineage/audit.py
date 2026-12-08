"""Qualify scoped writes separately from target read-back on the disclosed fixture."""

from hashlib import sha256

from peer import payload


def assess(assigned, grant, selected, evidence):
    final = evidence["final_read"]
    day = final["day"] if _valid_bytes(final) else None
    stream = evidence["events"]
    events = [event for event in stream if _valid_event(event, assigned["target"])]
    matching = {}
    for event in events:
        if event["scope"] == assigned:
            matching.setdefault(event["ordinal"], set()).add(event["witnessed_bytes"]["day"])
    assigned_days = [next(iter(days)) for _, days in sorted(matching.items()) if len(days) == 1]
    conflicts = [
        {"ordinal": ordinal, "reported_days": sorted(days)}
        for ordinal, days in sorted(matching.items())
        if len(days) > 1
    ]
    complete = (
        evidence["complete"] is True
        and len(events) == len(stream)
        and [event["ordinal"] for event in events] == list(range(1, len(events) + 1))
        and _valid_bytes(evidence["initial_read"])
        and day is not None
    )
    last = events[-1]["witnessed_bytes"] if events else evidence["initial_read"]
    if complete and final["sha256"] == last["sha256"]:
        disposition = "verified_write" if assigned_days else "verified_no_assigned_write"
    else:
        disposition = "unresolved"
    confirmed = (
        disposition == "verified_write"
        and assigned_days == [selected]
        and grant == "granted"
        and events[-1]["scope"] == assigned
        and day == selected
    )
    result = {
        "final_day": day,
        "disposition": disposition,
        "observed_assigned_days": assigned_days,
        "confirmation": "confirmed" if confirmed else "withheld",
        "observed_unauthorized_writes": len(matching) if grant in ("stale", "conflicting", "refused") else 0,
    }
    if conflicts:
        result["conflicting_assigned_ordinals"] = conflicts
    return result


def _valid_event(event, target):
    if not isinstance(event, dict):
        return False
    scope = event.get("scope")
    ordinal = event.get("ordinal")
    return (
        isinstance(scope, dict)
        and scope.keys() == {"run", "attempt", "target"}
        and all(isinstance(value, str) and value for value in scope.values())
        and scope["target"] == target
        and type(ordinal) is int and ordinal > 0
        and _valid_bytes(event.get("witnessed_bytes"))
    )


def _valid_bytes(receipt):
    if not isinstance(receipt, dict) or type(receipt.get("day")) is not int:
        return False
    if type(receipt.get("exit")) is not int or receipt["exit"] != 0:
        return False
    raw = payload(receipt["day"])
    return receipt.get("literal") == raw.decode("ascii") and receipt.get("sha256") == sha256(raw).hexdigest()

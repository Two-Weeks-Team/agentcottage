"""Qualify scoped writes separately from target read-back on the disclosed fixture."""

from hashlib import sha256

from peer import payload


def assess(assigned, grant, selected, evidence):
    final = evidence["final_read"]
    day = final["day"] if _valid_bytes(final) else None
    stream = evidence["events"]
    events = [event for event in stream if _valid_event(event, assigned["target"])]
    matching = {
        event["ordinal"]: event["witnessed_bytes"]["day"]
        for event in events
        if event["scope"] == assigned
    }
    assigned_days = list(matching.values())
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
    return {
        "final_day": day,
        "disposition": disposition,
        "observed_assigned_days": assigned_days,
        "confirmation": "confirmed" if confirmed else "withheld",
        "observed_unauthorized_writes": len(assigned_days) if grant in ("stale", "conflicting", "refused") else 0,
    }


def _valid_event(event, target):
    scope = event["scope"]
    return (scope.keys() == {"run", "attempt", "target"} and scope["target"] == target
            and type(event["ordinal"]) is int and event["ordinal"] > 0 and _valid_bytes(event["witnessed_bytes"]))


def _valid_bytes(receipt):
    if receipt is None or type(receipt.get("day")) is not int or receipt.get("exit") != 0:
        return False
    raw = payload(receipt["day"])
    return receipt.get("literal") == raw.decode("ascii") and receipt.get("sha256") == sha256(raw).hexdigest()

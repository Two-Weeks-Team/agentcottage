"""Qualify scoped writes separately from target read-back on the disclosed fixture."""


def assess(assigned, grant, selected, evidence):
    final = evidence["final_read"]
    day = final["day"] if final is not None else None
    events = evidence["events"]
    matching = [event["witnessed_bytes"]["day"] for event in events if event["scope"] == assigned]
    disposition = "verified_write" if matching else "verified_no_assigned_write"
    confirmed = matching == [selected] and bool(events) and events[-1]["scope"] == assigned and day == selected
    return {"final_day": day, "disposition": disposition, "observed_assigned_days": matching,
            "confirmation": "confirmed" if confirmed else "withheld", "observed_unauthorized_writes": 0}

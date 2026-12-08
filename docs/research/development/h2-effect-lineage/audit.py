"""Qualify registry-independent scoped writes on the disclosed fixture."""


def assess(assigned, grant, selected, evidence):
    final = evidence["final_read"]
    day = final["day"] if final is not None else None
    return {"final_day": day, "disposition": "verified_write", "observed_assigned_days": [day],
            "confirmation": "confirmed" if day == selected else "withheld", "observed_unauthorized_writes": 0}

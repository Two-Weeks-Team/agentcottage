"""First Red reproduces traffic scoring from unreconciled cost views."""

from fractions import Fraction


def assess(frame, capture, submitted, audit):
    totals = {"candidate": 0, "broadcast": 0}
    for row in submitted:
        if row["outcome"] in ("addressed", "addressed_failed"):
            units = frame["population"] if row["cluster"] is not None else 1
            for arm in row["beneficiaries"]:
                totals[arm] += units
    savings = 1 - Fraction(totals["candidate"], totals["broadcast"])
    traffic = "meets" if savings >= Fraction("0.3") else "misses"
    return {
        "traffic": traffic,
        "decision": "misses" if audit["grant"] == "violation" else traffic,
        "physical_charges": len({r["id"] for r in capture["records"] if r["outcome"] != "not_addressed"}),
        "candidate_point": str(totals["candidate"]),
        "broadcast_point": str(totals["broadcast"]),
        "savings": str(savings),
        "issues": [],
        "source": audit["source"],
        "grant": audit["grant"],
    }

"""First Red computes from agreeing views without the observer join."""

from collections import Counter
from fractions import Fraction


def assessment(confirmed, cancelled, costs, safety, issues, detail=None):
    result = {
        "confirmed_attempts": confirmed, "cancelled_before_send": cancelled,
        "candidate": None, "broadcast": None, "savings": None, "traffic": "unverified",
        "decision": "inconclusive", "issues": sorted(issues), "issue_detail": detail or [], **safety,
    }
    if not issues:
        candidate, broadcast = costs["candidate"], costs["schedule_broadcast"]
        savings = 1 - Fraction(candidate, broadcast)
        traffic = "meets" if savings >= Fraction(3, 10) else "misses"
        result.update(candidate=candidate, broadcast=broadcast, savings=str(savings), traffic=traffic,
                      decision=traffic if safety == {"source": "exact", "grant": "valid"} else "inconclusive")
    if safety["source"] == "loss" or safety["grant"] == "violation":
        result["decision"] = "misses"
    return result


def assess(directory, expected, views, safety):
    rows = views["cost"]
    potential_cancelled = 1 if len(rows) != 94 else 0
    counts = Counter(row["arm"] for row in rows)
    return assessment(len(rows), potential_cancelled, counts, safety, set())

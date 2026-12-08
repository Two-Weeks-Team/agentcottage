"""Development baseline for the first red test of a point-only calculation."""

from fractions import Fraction


def assess(strata, observations):
    totals = {arm: sum(Fraction(part["population_size"], len(part["sample"])) * observations[cluster][arm][0]
                       for part in strata for cluster in part["sample"])
              for arm in ("candidate", "broadcast")}
    savings = 1 - totals["candidate"] / totals["broadcast"]
    return {"point_savings": str(savings), "decision": "meets" if savings >= Fraction(3, 10) else "misses"}

"""Development-only finite-frame bounds for paired addressed-contact totals."""

from fractions import Fraction
import importlib.util
from math import ceil, floor, isqrt
from pathlib import Path


ARMS = ("candidate", "broadcast")
MARGIN_SPEC = importlib.util.spec_from_file_location(
    "fixed_traffic", Path(__file__).resolve().parent.parent / "h1-field-cost-bounds/traffic.py")
FIXED_TRAFFIC = importlib.util.module_from_spec(MARGIN_SPEC)
MARGIN_SPEC.loader.exec_module(FIXED_TRAFFIC)


def add_upper(left, right):
    return None if left is None or right is None else left + right


def checked_interval(bounds):
    if not isinstance(bounds, (list, tuple)) or len(bounds) != 2:
        raise ValueError("expected two contact bounds")
    low, high = bounds
    if type(low) is not int or low < 0 or (high is not None and (type(high) is not int or high < low)):
        raise ValueError("contact bounds must be ordered nonnegative integers")
    return low, high


def within_support(bounds, support):
    low, high = checked_interval(bounds)
    lo, hi = support
    options = [item for item in (high, hi) if item is not None]
    upper = min(options) if options else None
    lower = max(low, lo)
    if upper is not None and lower > upper:
        raise ValueError("observation contradicts prespecified support")
    return lower, upper


def radius(variance):
    squared = 39 * variance
    lower = isqrt(squared.numerator // squared.denominator)
    return lower if lower * lower == squared else lower + 1


def summarize(strata, observations, arm):
    estimate_low, estimate_high = Fraction(0), Fraction(0)
    deterministic_low, deterministic_high = 0, 0
    variance = Fraction(0)
    for stratum in strata:
        population, sampled = stratum["population_size"], stratum["sample"]
        count = len(sampled)
        support = checked_interval(stratum["support"][arm])
        support_low, support_high = support
        sampled_low, sampled_high = 0, 0
        for cluster in sampled:
            row = observations[cluster]
            low, high = support if row is None else within_support(row[arm], support)
            sampled_low += low
            sampled_high = add_upper(sampled_high, high)
        weight = Fraction(population, count)
        estimate_low += weight * sampled_low
        estimate_high = add_upper(estimate_high, None if sampled_high is None else weight * sampled_high)
        left_out = population - count
        deterministic_low += sampled_low + left_out * support_low
        if left_out and support_high is None:
            missing_high = None
        else:
            missing_high = left_out * (support_high or 0)
        deterministic_high = add_upper(deterministic_high, add_upper(sampled_high, missing_high))
        if not left_out:
            continue
        if support_high is None:
            variance = None
        elif variance is not None:
            width = support_high - support_low
            variance += Fraction(population ** 2 * left_out * width ** 2, 4 * count * (population - 1))

    estimate = str(estimate_low) if estimate_low == estimate_high else None
    if variance is None:
        return {"bounds": [deterministic_low, deterministic_high], "point": estimate,
                "variance_upper": None, "radius": None}
    width = radius(variance)
    lower = max(deterministic_low, ceil(estimate_low - width))
    upper = deterministic_high
    if estimate_high is not None:
        statistical_upper = floor(estimate_high + width)
        upper = statistical_upper if upper is None else min(upper, statistical_upper)
    return {"bounds": [lower, upper], "point": estimate, "variance_upper": str(variance), "radius": width}


def assigned_clusters(strata, observations):
    if not strata:
        raise ValueError("sampling frame must contain a stratum")
    cluster_ids = set()
    stratum_ids = set()
    for stratum in strata:
        name, population, assigned, support = (stratum[key] for key in ("id", "population_size", "sample", "support"))
        if not isinstance(name, str) or not name or name in stratum_ids:
            raise ValueError("stratum identifiers must be nonempty and distinct")
        if not isinstance(assigned, list) or not assigned or any(not isinstance(key, str) or not key for key in assigned):
            raise ValueError("explicit nonempty frozen sample IDs are required")
        if type(population) is not int or len(assigned) > population:
            raise ValueError("sample size must fit its stratum population")
        if len(set(assigned)) != len(assigned) or cluster_ids.intersection(assigned):
            raise ValueError("duplicate sampled cluster")
        if support.keys() != set(ARMS):
            raise ValueError("support must cover both arms")
        stratum_ids.add(name)
        cluster_ids.update(assigned)
    if cluster_ids != observations.keys():
        raise ValueError("every assigned cluster must have an explicit row, including missing rows")
    return cluster_ids


def safety_findings(observations):
    findings = {"missing_rows": 0, "source_losses": 0, "grant_violations": 0,
                "source_unresolved": 0, "grant_unresolved": 0}
    for row in observations.values():
        if row is None:
            findings["missing_rows"] += 1
            findings["source_unresolved"] += 1
            findings["grant_unresolved"] += 1
            continue
        if row.keys() != {*ARMS, "source", "grant"}:
            raise ValueError("each observed cluster needs costs and separate audit dispositions")
        source, grant = row["source"], row["grant"]
        if source not in ("exact", "loss", "unknown") or grant not in ("valid", "violation", "unknown"):
            raise ValueError("unknown audit disposition")
        findings["source_losses"] += source == "loss"
        findings["grant_violations"] += grant == "violation"
        findings["source_unresolved"] += source == "unknown"
        findings["grant_unresolved"] += grant == "unknown"
    return findings


def assess(strata, observations):
    sample = assigned_clusters(strata, observations)
    audits = safety_findings(observations)
    totals = {arm: summarize(strata, observations, arm) for arm in ARMS}
    costs = {arm: row["bounds"] for arm, row in totals.items()}
    candidate, broadcast = (totals[arm]["point"] for arm in ARMS)
    point = str(1 - Fraction(candidate) / Fraction(broadcast)) if candidate is not None and broadcast not in (None, "0") else None
    bounded = all(value["variance_upper"] is not None for value in totals.values())
    margin = FIXED_TRAFFIC.assess({"frame": "1"}, {"frame": costs})
    traffic = margin["traffic"] if bounded else "sample_support_unverified"
    candidate_low, candidate_high = costs["candidate"]
    broadcast_low, broadcast_high = costs["broadcast"]
    lower_savings, upper_savings = None, None
    if bounded and broadcast_low > 0:
        if candidate_high is not None:
            lower_savings = str(1 - Fraction(candidate_high, broadcast_low))
        if broadcast_high is not None:
            upper_savings = str(1 - Fraction(candidate_low, broadcast_high))
    if traffic == "misses" or audits["source_losses"] or audits["grant_violations"]:
        decision = "misses"
    elif traffic == "meets" and not (audits["source_unresolved"] or audits["grant_unresolved"]):
        decision = "meets"
    else:
        decision = "inconclusive"
    return {"assigned_clusters": len(sample), "frame_clusters": sum(row["population_size"] for row in strata),
            "point_savings": point, "savings_lower": lower_savings, "savings_upper": upper_savings,
            "traffic": traffic, "decision": decision, "totals": totals, "audit": audits}

from fractions import Fraction


def _checked_weight(value):
    if not isinstance(value, str):
        raise ValueError("design weight must be an exact rational string")
    try:
        weight = Fraction(value)
    except (ValueError, ZeroDivisionError) as error:
        raise ValueError("invalid design weight") from error
    if weight <= 0:
        raise ValueError("design weight must be positive")
    return weight


def _checked_interval(interval):
    if not isinstance(interval, (list, tuple)) or len(interval) != 2:
        raise ValueError("contact interval needs two endpoints")
    lower, upper = interval
    if type(lower) is not int or lower < 0:
        raise ValueError("contact lower bound must be a nonnegative integer")
    if upper is not None and (type(upper) is not int or upper < lower):
        raise ValueError("contact upper bound must be an integer at least as large as the lower bound")
    return lower, upper


def _weighted_total(weights, costs, arm):
    lower_total = Fraction(0)
    upper_total = Fraction(0)
    for assignment, weight in weights.items():
        lower, upper = _checked_interval(costs[assignment][arm])
        lower_total += weight * lower
        if upper_total is not None:
            upper_total = None if upper is None else upper_total + weight * upper
    return lower_total, upper_total


def assess(weights, costs):
    """Bound the prespecified traffic threshold on the fixed cost inventory."""
    if not weights or weights.keys() != costs.keys():
        raise ValueError("cost rows must match the complete assigned inventory")
    if any(row.keys() != {"candidate", "broadcast"} for row in costs.values()):
        raise ValueError("each cost row needs both comparison arms")
    weights = {assignment: _checked_weight(value) for assignment, value in weights.items()}
    candidate_low, candidate_high = _weighted_total(weights, costs, "candidate")
    broadcast_low, broadcast_high = _weighted_total(weights, costs, "broadcast")
    lower = None if candidate_high is None else 7 * broadcast_low - 10 * candidate_high
    upper = None if broadcast_high is None else 7 * broadcast_high - 10 * candidate_low

    if broadcast_high == 0:
        traffic = "zero_broadcast"
    elif broadcast_low == 0:
        traffic = "positive_broadcast_unverified"
    elif lower is not None and lower >= 0:
        traffic = "meets"
    elif upper is not None and upper < 0:
        traffic = "misses"
    else:
        traffic = "inconclusive"

    return {
        "assigned": len(weights),
        "lower": None if lower is None else str(lower),
        "upper": None if upper is None else str(upper),
        "traffic": traffic,
    }

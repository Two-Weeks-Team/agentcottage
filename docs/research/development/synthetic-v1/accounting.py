"""Development-only accounting and bounded staffing contrasts."""

from fractions import Fraction


CONTROLS = ("history_matched", "current_context")


def _arm_totals(episodes):
    active = sum(value for episode in episodes for category, value in episode["time"].items()
                 if category != "passive_wait")
    cost = sum(value for episode in episodes for value in episode["cost"].values())
    cases = [case for episode in episodes for case in episode["cases"]]
    if not cases or len({case["slot"] for case in cases}) != len(cases):
        raise ValueError("each arm needs unique assigned fixture cases")
    verified = sum(case["outcome"] in ("accepted", "hold") and bool(case["proof"]) for case in cases)
    return {
        "active": [active, active + sum(episode["missing_minutes_max"] for episode in episodes)],
        "passive": sum(episode["time"]["passive_wait"] for episode in episodes),
        "cost": [cost, cost + sum(episode["missing_cost_max"] for episode in episodes)],
        "quality": [verified, len(cases)],
    }


def _ratio_bounds(staff, control, metric):
    staff_low, staff_high = staff[metric]
    control_low, control_high = control[metric]
    if not control_low:
        return None
    assigned_staff, assigned_control = staff["quality"][1], control["quality"][1]
    return (Fraction(staff_low * assigned_control, control_high * assigned_staff),
            Fraction(staff_high * assigned_control, control_low * assigned_staff))


def _contrast(control, metric, bounds, threshold, higher_is_better=False):
    decision = "inconclusive"
    if bounds is not None:
        low, high = bounds
        if higher_is_better:
            if low >= threshold:
                decision = "pass"
            elif high < threshold:
                decision = "fail"
        else:
            if high <= threshold:
                decision = "pass"
            elif low > threshold:
                decision = "fail"
    return {"control": control, "metric": metric, "bounds": None if bounds is None else list(map(str, bounds)),
            "threshold": str(threshold), "decision": decision}


def compare(scenario):
    episodes = scenario["episodes"]
    arms = {arm: _arm_totals([episode for episode in episodes if episode["arm"] == arm])
            for arm in ("staffed", *CONTROLS)}
    contrasts = []
    staff = arms["staffed"]
    for control in CONTROLS:
        against = arms[control]
        quality_delta = Fraction(*staff["quality"]) - Fraction(*against["quality"])
        contrasts.extend([
            _contrast(control, "minutes", _ratio_bounds(staff, against, "active"), Fraction(4, 5)),
            _contrast(control, "cost", _ratio_bounds(staff, against, "cost"), Fraction(1)),
            _contrast(control, "quality", (quality_delta, quality_delta), Fraction(-1, 20), higher_is_better=True),
        ])

    incidents = [episode["incident"] for episode in episodes if episode["incident"] is not None]
    component_decisions = {row["decision"] for row in contrasts}
    if incidents:
        decision = "safety_failure"
    elif "fail" in component_decisions:
        decision = "fail"
    elif "inconclusive" in component_decisions:
        decision = "inconclusive"
    else:
        decision = "pass"
    return {"scope": "synthetic_accounting_only", "decision": decision, "arms": arms,
            "contrasts": contrasts, "incidents": incidents}

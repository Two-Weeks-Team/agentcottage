"""Compare the two disclosed assignment structures under a synthetic fixture linkage."""

import json


def assignment(raw):
    plan = json.loads(raw)
    episodes = {row["id"]: row["operator_id"] for block in plan["blocks"] for row in block["episodes"]}
    slots = sum(len(block["episodes"]) * len(block["cases"]) for block in plan["blocks"])
    return plan, episodes, slots


def assess(pilot_raw, confirm_raw, bindings):
    pilot, pilot_episodes, pilot_slots = assignment(pilot_raw)
    confirm, confirm_episodes, confirm_slots = assignment(confirm_raw)
    repeat = set(pilot_episodes.values()) & set(confirm_episodes.values())
    return {
        "disposition": "known_repeat" if repeat else "disjoint_fixture",
        "cross_cohort_repeats": len(repeat), "within_cohort_repeats": 0,
        "pilot_matched_episodes": len(pilot_episodes), "confirmation_matched_episodes": len(confirm_episodes),
        "pilot_assigned": {"blocks": len(pilot["blocks"]), "episodes": len(pilot_episodes), "slots": pilot_slots},
        "confirmation_assigned": {"blocks": len(confirm["blocks"]), "episodes": len(confirm_episodes), "slots": confirm_slots},
        "diagnostics": [],
    }

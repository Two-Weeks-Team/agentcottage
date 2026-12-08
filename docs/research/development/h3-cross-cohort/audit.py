"""Compare the two disclosed assignment structures under a synthetic fixture linkage."""

from collections import defaultdict
from hashlib import sha256
import json


FIXTURE_NAMESPACE = "development-h3-linkage-v1"


def assignment(raw):
    plan = json.loads(raw)
    episodes = {row["id"]: row["operator_id"] for block in plan["blocks"] for row in block["episodes"]}
    slots = sum(len(block["episodes"]) * len(block["cases"]) for block in plan["blocks"])
    return plan, episodes, slots


def bound_subjects(raw, plan, episodes, receipt):
    if not isinstance(receipt, dict) or receipt.get("namespace") != FIXTURE_NAMESPACE:
        return [], ["unverified_comparison_namespace"]
    if receipt.get("plan_sha256") != sha256(raw).hexdigest() or receipt.get("cohort") != plan["cohort_id"]:
        return [], ["different_plan_or_cohort"]
    if not isinstance(receipt.get("rows"), list):
        return [], ["missing_binding_rows"]

    mapped = defaultdict(list)
    issues = set()
    for row in receipt["rows"]:
        if not isinstance(row, dict) or not isinstance(row.get("episode"), str):
            issues.add("malformed_binding_row")
            continue
        episode = row["episode"]
        if episode not in episodes or row.get("operator") != episodes[episode]:
            issues.add("unmatched_episode_or_operator")
            continue
        subject = row.get("subject")
        mapped[episode].append(subject if isinstance(subject, str) and subject else None)
    subjects = []
    for episode in episodes:
        claims = mapped[episode]
        if len(claims) == 1 and claims[0] is not None:
            subjects.append(claims[0])
        else:
            issues.add("unresolved_episode_binding")
    return subjects, sorted(issues)


def assess(pilot_raw, confirm_raw, bindings):
    pilot, pilot_episodes, pilot_slots = assignment(pilot_raw)
    confirm, confirm_episodes, confirm_slots = assignment(confirm_raw)
    pilot_subjects, pilot_issues = bound_subjects(pilot_raw, pilot, pilot_episodes, bindings.get("pilot"))
    confirm_subjects, confirm_issues = bound_subjects(confirm_raw, confirm, confirm_episodes, bindings.get("confirmation"))
    repeat = len(set(pilot_subjects) & set(confirm_subjects))
    within = len(pilot_subjects) - len(set(pilot_subjects)) + len(confirm_subjects) - len(set(confirm_subjects))
    diagnostics = [f"pilot:{issue}" for issue in pilot_issues] + [f"confirmation:{issue}" for issue in confirm_issues]
    if pilot["cohort_id"] == confirm["cohort_id"]:
        diagnostics.append("same_cohort_label")
    if repeat or within:
        disposition = "known_repeat"
    else:
        disposition = "unresolved" if diagnostics else "disjoint_fixture"
    return {
        "disposition": disposition,
        "cross_cohort_repeats": repeat, "within_cohort_repeats": within,
        "pilot_matched_episodes": len(pilot_subjects), "confirmation_matched_episodes": len(confirm_subjects),
        "pilot_assigned": {"blocks": len(pilot["blocks"]), "episodes": len(pilot_episodes), "slots": pilot_slots},
        "confirmation_assigned": {"blocks": len(confirm["blocks"]), "episodes": len(confirm_episodes), "slots": confirm_slots},
        "diagnostics": diagnostics,
    }

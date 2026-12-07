"""Reconcile synthetic H3 time and cost projections against scoped sources."""
import hashlib
import json

ENDPOINTS = ("active", "cost")
ENDPOINT_FIELDS = frozenset(ENDPOINTS)
MEASUREMENT_FIELDS = ("complete", "missing_upper", "rows")
ABSENT = object()


class AuditError(ValueError):
    """Bundle-level failure before endpoint reconciliation."""


def canonical(value):
    return json.dumps(
        value, sort_keys=True, ensure_ascii=False, separators=(",", ":")
    ).encode("utf-8")


def digest(value):
    return hashlib.sha256(canonical(value)).hexdigest()


def blocked(reason):
    return [reason, None, None]


def reconcile(endpoint, episode, recorder, ceiling, source, submitted):
    if source is ABSENT:
        if submitted is ABSENT:
            return ["missing", 0, ceiling]
        return blocked("unbacked_projection")
    if not isinstance(source, dict):
        return blocked("invalid_capture")
    if source.get("episode") != episode:
        return blocked("wrong_capture_episode")
    if source.get("recorder") != recorder:
        return blocked("wrong_recorder")
    complete = source["complete"]
    missing_upper = source["missing_upper"]
    if (
        type(complete) is not bool
        or type(missing_upper) is not int
        or missing_upper < 0
        or complete != (missing_upper == 0)
    ):
        return blocked("invalid_capture_coverage")
    rows = source["rows"]
    if any(row["basis"] != "observed" for row in rows):
        return blocked("nonobserved_capture_row")
    if submitted is ABSENT:
        return blocked("projection_omits_capture")
    selected = {key: source[key] for key in MEASUREMENT_FIELDS}
    if canonical(selected) != canonical(submitted):
        return blocked("projection_disagrees")

    if endpoint == "active":
        low = sum(row["end"] - row["start"] for row in rows if row["category"] != "passive_wait")
    else:
        low = sum(row["minor_units"] for row in rows)
    return ["exact" if complete else "bounded", low, low + missing_upper]


def audit(bundle, pins):
    assignment = bundle["assignment"]
    capture = bundle["capture"]
    if digest(assignment) != pins["assignment"]:
        raise AuditError("assignment_digest_mismatch")
    if digest(capture) != pins["capture"]:
        raise AuditError("capture_digest_mismatch")
    if capture["assignment_sha256"] != pins["assignment"]:
        raise AuditError("capture_assignment_mismatch")
    episodes = assignment["episodes"]
    recorders = assignment["recorders"]
    ineligible = {episode["operator"] for episode in episodes.values()}
    ineligible.add(assignment["coordinator"])
    if (
        recorders.keys() != ENDPOINT_FIELDS
        or len(set(recorders.values())) != len(ENDPOINTS)
        or ineligible.intersection(recorders.values())
    ):
        raise AuditError("nonindependent_recorders")

    sources = capture["episodes"]
    projection = bundle["projection"]
    for records in (sources, projection):
        if records.keys() - episodes.keys():
            raise AuditError("unknown_episode")
        if any(fields.keys() - ENDPOINT_FIELDS for fields in records.values()):
            raise AuditError("unknown_endpoint")

    result = {
        "scope": "synthetic_h3_measurement_binding",
        "disposition": "reconciled",
        "assigned_slots": sum(episode["slots"] for episode in episodes.values()),
        "episodes": {},
    }
    for episode_id, episode in episodes.items():
        summary = {"arm": episode["arm"], "assigned_slots": episode["slots"]}
        receipts = sources.get(episode_id, {})
        submitted = projection.get(episode_id, {})
        for endpoint in ENDPOINTS:
            verdict = reconcile(
                endpoint,
                episode_id,
                recorders[endpoint],
                episode[f"{endpoint}_ceiling"],
                receipts.get(endpoint, ABSENT),
                submitted.get(endpoint, ABSENT),
            )
            summary[endpoint] = verdict
            if verdict[1] is None:
                result["disposition"] = "withheld"
        result["episodes"][episode_id] = summary
    return result

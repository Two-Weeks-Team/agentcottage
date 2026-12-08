"""Reconcile disclosed cost views against exactly pinned observer evidence."""

from collections import Counter
from fractions import Fraction
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import tempfile

from cryptography.exceptions import InvalidSignature


REVIEWED_VERIFIER = (Path(__file__).resolve().parents[2]
                     / "evidence/independent/h1-transport-coverage/check_coverage.py")
CHECK_SPEC = importlib.util.spec_from_file_location("historical_observer_verifier", REVIEWED_VERIFIER)
CHECK = importlib.util.module_from_spec(CHECK_SPEC)
CHECK_SPEC.loader.exec_module(CHECK)

EXPECTED_VIEWS = {"meter", "cost"}
TEXT_FIELDS = {"nonce", "run", "request_sha256", "channel", "outcome", "arm"}
CAPTURE_FILES = {"plan.json", "roster.json", "scope.json", "observations.json", "cost.json"}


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
    if result["traffic"] == "misses" or safety["source"] == "loss" or safety["grant"] == "violation":
        result["decision"] = "misses"
    return result


def snapshot(directory, expected):
    if expected.keys() != CAPTURE_FILES:
        return None
    try:
        captured = {name: (directory / name).read_bytes() for name in sorted(CAPTURE_FILES)}
    except OSError:
        return None
    if any(sha256(content).hexdigest() != expected[name] for name, content in captured.items()):
        return None
    return captured


def observer_attempts(captured):
    if not __debug__:
        raise ValueError("historical observer verification requires enabled assertions")
    # The reviewed verifier takes paths. Verify the same copied bytes that passed the external pin.
    with tempfile.TemporaryDirectory(prefix="agentcottage-pinned-observer-") as folder:
        frozen = Path(folder)
        for name, content in captured.items():
            (frozen / name).write_bytes(content)
        channels, records = CHECK.verify_observations(frozen)
    assignments = json.loads(captured["cost.json"])["assignments"]
    arm_by_run = {assignment["run"]: assignment["arm"] for assignment in assignments}
    if len(assignments) != len(arm_by_run):
        raise ValueError("duplicate independently pinned run assignment")
    charged, cancelled, pending = {}, set(), set()
    for nonce, record in records.items():
        state = record["state"]
        arm = arm_by_run[record["run"]]
        if state == "attempted":
            physical = {key: record[key] for key in ("run", "channel", "request_sha256", "outcome")}
            charged[nonce] = {**physical, "nonce": nonce, "arm": arm, "units": 1}
        elif state == "cancelled_before_send":
            cancelled.add(nonce)
        elif state == "pending":
            pending.add(nonce)
        else:
            raise ValueError("unknown attempt disposition")
    return channels, charged, cancelled, pending


def compare_views(charged, cancelled, pending, views):
    detail = set()
    for name in EXPECTED_VIEWS & views.keys():
        rows = views[name]
        if not isinstance(rows, list):
            detail.add(("malformed_view", name, "entire_view"))
            continue
        seen = set()
        for ordinal, row in enumerate(rows, start=1):
            if (not isinstance(row, dict) or row.keys() != TEXT_FIELDS | {"units"}
                    or any(not isinstance(row[key], str) or not row[key] for key in TEXT_FIELDS)
                    or type(row["units"]) is not int):
                detail.add(("malformed_charge_row", name, f"row:{ordinal}"))
                continue
            nonce = row["nonce"]
            if nonce in seen:
                detail.add(("duplicate_attempt", name, nonce))
            seen.add(nonce)
            if nonce in cancelled:
                detail.add(("cancelled_as_charge", name, nonce))
            elif nonce in pending:
                detail.add(("pending_as_charge", name, nonce))
            elif nonce not in charged:
                detail.add(("phantom_attempt", name, nonce))
            elif row != charged[nonce]:
                detail.add(("binding_mismatch", name, nonce))
        for nonce in charged.keys() - seen:
            detail.add(("missing_attempt", name, nonce))
    for nonce in pending:
        detail.add(("pending_boundary", "observer", nonce))
    return sorted(detail)


def assess(directory, expected, views, safety):
    captured = snapshot(directory, expected)
    if captured is None:
        return assessment(None, None, {}, safety, {"untrusted_capture_bytes"})
    try:
        channels, charged, cancelled, pending = observer_attempts(captured)
    except (AssertionError, InvalidSignature, KeyError, OSError, TypeError, ValueError):
        return assessment(None, None, {}, safety, {"observer_invalid"})

    findings = compare_views(charged, cancelled, pending, views)
    issues = {issue for issue, _, _ in findings}
    if views.keys() != EXPECTED_VIEWS:
        issues.add("view_set_mismatch")
    counts = Counter(row["arm"] for row in charged.values())
    if not issues and counts["schedule_broadcast"] == 0:
        issues.add("broadcast_denominator_zero")
    detail = [
        {"issue": issue, "view": view, ("row_ref" if issue.startswith("malformed_") else "nonce"): ref}
        for issue, view, ref in findings
    ]
    result = assessment(len(charged), len(cancelled), counts, safety, issues, detail)
    return {**result, "confirmed_by_arm": dict(counts), "observer_channel_entries": channels}

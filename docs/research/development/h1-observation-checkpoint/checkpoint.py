"""Verify a pinned first synthetic observation and any separately pinned audit history."""

from hashlib import sha256
import importlib.util
import json
from pathlib import Path

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


DOMAIN = "agentcottage.development.h1-observation-receipt.v1"
JOIN_PATH = Path(__file__).resolve().parents[1] / "h1-observer-cost-join/join.py"
JOIN_SPEC = importlib.util.spec_from_file_location("observer_cost_join", JOIN_PATH)
JOIN = importlib.util.module_from_spec(JOIN_SPEC)
JOIN_SPEC.loader.exec_module(JOIN)


class ReceiptRefusal(ValueError):
    """Carry a stable observation refusal code."""


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(value):
    return sha256(value).hexdigest()


def is_digest(value):
    return isinstance(value, str) and len(value) == 64 and all(character in "0123456789abcdef" for character in value)


def receipt_entries(raw, pin, scope_raw):
    if not isinstance(raw, bytes) or digest(raw) != pin:
        raise ReceiptRefusal("receipt_pin_mismatch")
    try:
        record, scope = json.loads(raw), json.loads(scope_raw)
        if (not isinstance(record, dict) or record.keys() != {"signature", "statement"}
                or canonical(record) != raw):
            raise ValueError("not a canonical receipt")
        signature = bytes.fromhex(record["signature"])
        statement = record["statement"]
        if not isinstance(statement, dict) or statement.keys() != {"domain", "scope_sha256", "entries"}:
            raise ValueError("invalid receipt statement")
        key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(scope["receipt_key_public_hex"]))
        key.verify(signature, canonical(statement))
        entries = statement["entries"]
        if not isinstance(entries, list):
            raise ValueError("entries must be an array")
        for sequence, entry in enumerate(entries, start=1):
            if not isinstance(entry, dict) or type(entry.get("sequence")) is not int or entry["sequence"] != sequence:
                raise ValueError("invalid sequence")
            if entry.get("kind") == "capture" and entry.keys() == {"sequence", "kind", "bundle_sha256"}:
                if not is_digest(entry["bundle_sha256"]):
                    raise ValueError("invalid bundle digest")
            elif entry.get("kind") != "score_open" or entry.keys() != {"sequence", "kind"}:
                raise ValueError("invalid receipt event")
    except InvalidSignature:
        raise ReceiptRefusal("receipt_signature_invalid") from None
    except (AttributeError, KeyError, TypeError, ValueError):
        raise ReceiptRefusal("receipt_structure_invalid") from None
    if statement["domain"] != DOMAIN or statement["scope_sha256"] != digest(scope_raw):
        raise ReceiptRefusal("receipt_scope_mismatch")
    return entries


def captures(entries):
    return sorted({entry["bundle_sha256"] for entry in entries if entry["kind"] == "capture"})


def audit_current(first_entries, current, current_pin, scope, selected, require_current):
    if current is None and current_pin is None:
        return ("audit_history_required" if require_current else None), []
    try:
        entries = receipt_entries(current, current_pin, scope)
    except ReceiptRefusal as error:
        return str(error), []
    if entries[:len(first_entries)] != first_entries:
        return "witnessed_prefix_changed", []
    later = entries[len(first_entries):]
    if any(entry["kind"] != "capture" for entry in later):
        return "current_boundary_invalid", captures(later)
    later_digests = captures(later)
    if any(item != selected for item in later_digests):
        return "post_score_conflict", later_digests
    return None, later_digests


def assess(scope, first, first_pin, current, current_pin, labels, capture, bundle, views, safety, require_current=False):
    result = {
        "admission": "withheld", "published": None, "confirmed": None, "current_candidate": None,
        "first_candidate": None, "decision": "inconclusive", "issues": [], "first_replay": None,
        "first_checkpoint_pin": first_pin, "current_checkpoint_pin": current_pin,
        "pre_score_bundles": [], "post_score_bundles": [], "first_bundle_sha256": None,
        **safety,
    }
    if safety["source"] == "loss" or safety["grant"] == "violation":
        result["decision"] = "misses"
    try:
        entries = receipt_entries(first, first_pin, scope)
    except ReceiptRefusal as error:
        return {**result, "issues": [str(error)]}
    openings = [entry["sequence"] for entry in entries if entry["kind"] == "score_open"]
    if not entries or openings != [len(entries)]:
        return {**result, "issues": ["first_boundary_invalid"]}
    pre_score = captures(entries)
    result["pre_score_bundles"] = pre_score
    if not pre_score:
        return {**result, "issues": ["no_pre_score_capture"]}
    if len(pre_score) != 1:
        return {**result, "issues": ["pre_score_conflict"]}
    selected, = pre_score
    result.update(published=labels.get(selected), first_bundle_sha256=selected)
    if selected != digest(canonical(bundle)):
        return {**result, "issues": ["capture_not_first"]}

    expected_scope = json.loads(scope)
    for field in ("scope", "plan", "roster"):
        expected_digest = expected_scope.get(f"{field}_sha256")
        if not is_digest(expected_digest) or bundle.get(f"{field}.json") != expected_digest:
            return {**result, "issues": ["capture_scope_mismatch"]}

    replay = JOIN.assess(capture, bundle, views, safety)
    result.update(confirmed=replay["confirmed_attempts"], first_candidate=replay["candidate"], first_replay=replay)
    issue, later_digests = audit_current(entries, current, current_pin, scope, selected, require_current)
    issues = sorted(set(replay["issues"]) | ({issue} if issue else set()))
    result.update(post_score_bundles=later_digests, issues=issues)
    if not issues:
        result.update(admission="admitted", current_candidate=replay["candidate"], decision=replay["decision"])
    return result

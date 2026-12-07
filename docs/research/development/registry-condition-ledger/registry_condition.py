"""Development-only registry condition ledger."""

import hashlib
import json

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


ROLES = {"custodian", "meter", "observer"}
ARMS = {"candidate", "schedule_broadcast", "frozen_r21", "independent_comparator"}
REQUEST_FIELDS = ("root", "arm", "run", "nonce")


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(value):
    return hashlib.sha256(canonical(value)).hexdigest()


def signed_payload(domain, role, key, envelope):
    try:
        payload = envelope["payload"]
        if not isinstance(payload, dict):
            return None
        message = canonical({"domain": domain, "role": role, "payload": payload})
        Ed25519PublicKey.from_public_bytes(key).verify(bytes.fromhex(envelope["signature"]), message)
    except (KeyError, TypeError, ValueError, InvalidSignature):
        return None
    return payload


def valid_digest(value):
    return (isinstance(value, str) and len(value) == 64
            and all(character in "0123456789abcdef" for character in value))


def inventory_matches(contract, inventory):
    required = {"complete": set(contract["roots"]), "intermittent": set(contract["intermittent_offered"]),
                "unavailable": set()}
    state = inventory.get("state")
    roots = inventory.get("roots")
    if (not isinstance(state, str) or state not in required or inventory.get("plan") != contract["plan"]
            or inventory.get("profile") != contract["profile"] or not isinstance(roots, dict)
            or set(roots) != set(contract["roots"])):
        return False
    for root, entry in roots.items():
        offered = root in required[state]
        if (not isinstance(entry, dict) or entry.get("offered") is not offered
                or entry.get("routes") != contract["roots"][root] or not valid_digest(entry.get("snapshot_sha256"))):
            return False
        reply_pin = entry.get("reply_sha256")
        if (offered and not valid_digest(reply_pin)) or (not offered and reply_pin is not None):
            return False
    return True


def summarize(attempts, uncontacted, issues):
    disposition = "condition_consistent" if attempts else "assignment_only"
    if issues:
        disposition = "withheld"
    return {"disposition": disposition, "confirmed_registry_attempts": attempts,
            "issues": issues, "uncontacted_roots": uncontacted}


def by_nonce(rows):
    if not isinstance(rows, list) or any(not isinstance(row, dict) or not valid_digest(row.get("nonce")) for row in rows):
        return None
    indexed = {row["nonce"]: row for row in rows}
    return indexed if len(indexed) == len(rows) else None


def delivery_issue(attempt, receipt, assigned):
    if receipt is None:
        return "missing_delivery_receipt"
    if any(receipt.get(field) != attempt[field] for field in REQUEST_FIELDS):
        return "receipt_scope_mismatch"
    if receipt.get("outcome") == "unrecorded":
        return "unresolved_delivery"
    if assigned["offered"]:
        expected = ("delivered", assigned["reply_sha256"], assigned["snapshot_sha256"])
    else:
        expected = ("timeout", None, None)
    observed = tuple(receipt.get(field) for field in ("outcome", "reply_sha256", "snapshot_sha256"))
    return None if observed == expected else "registry_proof_mismatch"


def valid_attempt(row, roots):
    return (isinstance(row.get("root"), str) and row["root"] in roots
            and isinstance(row.get("arm"), str) and row["arm"] in ARMS
            and isinstance(row.get("run"), str) and bool(row["run"]))


def verify(contract, expected_inventory, roster, inventory, meter, observer):
    """Check synthetic condition and delivery agreement while retaining metered attempts."""
    try:
        keys = {role: bytes.fromhex(roster[role]) for role in ROLES}
    except (KeyError, TypeError, ValueError):
        return summarize(None, None, ["capture_roles_not_distinct"])
    if set(roster) != ROLES or len(set(keys.values())) != 3 or any(len(key) != 32 for key in keys.values()):
        return summarize(None, None, ["capture_roles_not_distinct"])

    domain = contract["scope"]
    attempts = signed_payload(domain, "meter", keys["meter"], meter)
    if attempts is None or attempts.get("inventory_sha256") != expected_inventory:
        return summarize(None, None, ["meter_not_bound_to_inventory"])
    addressed = by_nonce(attempts.get("attempts"))
    if addressed is None or not all(valid_attempt(row, contract["roots"]) for row in addressed.values()):
        return summarize(None, None, ["invalid_metered_attempts"])
    charged = len(addressed)
    uncontacted = len(set(contract["roots"]) - {row["root"] for row in addressed.values()})

    assigned = signed_payload(domain, "custodian", keys["custodian"], inventory)
    if assigned is None or digest(assigned) != expected_inventory:
        return summarize(charged, uncontacted, ["inventory_pin_mismatch"])
    if not inventory_matches(contract, assigned):
        return summarize(charged, uncontacted, ["inventory_condition_mismatch"])

    observed = signed_payload(domain, "observer", keys["observer"], observer)
    if observed is None:
        return summarize(charged, uncontacted, ["observer_signature_invalid"])
    if observed.get("inventory_sha256") != expected_inventory:
        return summarize(charged, uncontacted, ["observer_not_bound_to_inventory"])
    receipts = by_nonce(observed.get("receipts"))
    if receipts is None:
        return summarize(charged, uncontacted, ["duplicate_delivery_receipt"])
    issues = ["unmetered_delivery_receipt"] if receipts.keys() - addressed.keys() else []
    for nonce, attempt in sorted(addressed.items()):
        issue = delivery_issue(attempt, receipts.get(nonce), assigned["roots"][attempt["root"]])
        if issue is not None:
            issues.append(issue)
    return summarize(charged, uncontacted, issues)

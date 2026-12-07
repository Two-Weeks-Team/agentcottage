"""Verify current status and cached closure using only the public study directory."""

from dataclasses import dataclass
import hashlib
import json

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def digest(value):
    return hashlib.sha256(value).hexdigest()


@dataclass(frozen=True)
class Signed:
    role: str
    body: bytes
    signature: bytes


def verify(record, public_key):
    try:
        Ed25519PublicKey.from_public_bytes(public_key).verify(record.signature, record.body)
        payload = json.loads(record.body)
    except (InvalidSignature, ValueError):
        return None
    if isinstance(payload, dict) and canonical(payload) == record.body:
        return payload
    return None


def qualify(contract, keys, votes, status, *, context, tick, bindings):
    if not votes:
        return "no-proof"
    current = verify(status, keys["status"]) if status and status.role == "status" else None
    expected_status = {**context, "domain": contract["domains"]["status"], "tick": tick}
    current_fields = set(expected_status) | {"revoked_witnesses", "revoked_certificates"}
    if (current is None or current.keys() != current_fields
            or any(current[key] != value for key, value in expected_status.items())
            or not isinstance(current["revoked_witnesses"], list)
            or not isinstance(current["revoked_certificates"], list)):
        return "status"

    witnesses = {role: key for role, key in keys.items() if role != "status"}
    if len(set(keys.values())) != len(keys):
        return "quorum"
    verified = []
    for vote in votes:
        if vote.role in witnesses and vote.role not in current["revoked_witnesses"]:
            claim = verify(vote, witnesses[vote.role])
            if claim is not None:
                verified.append((vote, claim))
    if not verified:
        return "quorum"

    expected = {**context, "domain": contract["domains"]["certificate"]}
    fields = set(expected) | {"bindings", "issued_at", "until"}
    contemporaneous = []
    for vote, claim in verified:
        if (claim.keys() == fields
                and all(claim[key] == value for key, value in expected.items())
                and isinstance(claim["bindings"], list)
                and type(claim["issued_at"]) is int and type(claim["until"]) is int):
            contemporaneous.append((vote, claim))
    if not contemporaneous:
        return "context"
    if any(digest(vote.body) in current["revoked_certificates"] for vote, _ in contemporaneous):
        return "revoked"
    eligible = [(vote, claim) for vote, claim in contemporaneous if claim["issued_at"] <= tick < claim["until"]]
    if not eligible:
        return "lease"
    if len({vote.body for vote, _ in eligible}) != 1:
        return "disagreement"
    if eligible[0][1]["bindings"] != bindings:
        return "context"
    return "qualified" if len({vote.role for vote, _ in eligible}) >= contract["quorum"] else "quorum"

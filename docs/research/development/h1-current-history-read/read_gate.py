"""Verify a separately signed synthetic current-history read before retrospective comparison."""

import importlib.util
import json
from pathlib import Path

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


AUTHORITY_SCHEMA = "agentcottage.development.h1-audit-read-authority.v1"
CHALLENGE_SCHEMA = "agentcottage.development.h1-audit-challenge.v1"
READER_ROLE = "synthetic-publication-route-observer"
READ_DOMAIN = "agentcottage.development.h1-audit-register-read.v1"
CHALLENGE_FIELDS = {"schema", "register_id", "audit_id", "nonce", "scope_sha256", "first_checkpoint_sha256",
                    "issued_s", "expires_s"}
READ_FIELDS = {"domain", "register_id", "challenge_sha256", "current_sha256", "read_s"}
CHECKPOINT_PATH = Path(__file__).resolve().parents[1] / "h1-observation-checkpoint/checkpoint.py"
SPEC = importlib.util.spec_from_file_location("checkpoint_for_current_read", CHECKPOINT_PATH)
CHECKPOINT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECKPOINT)
CANONICAL, DIGEST, IS_DIGEST = CHECKPOINT.canonical, CHECKPOINT.digest, CHECKPOINT.is_digest


class ReadRefusal(ValueError):
    """Carry a stable retrospective read refusal code."""


def unique_members(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise ValueError("duplicate JSON object key")
        obj[key] = value
    return obj


def pinned_object(raw, pin, label):
    if not isinstance(raw, bytes) or DIGEST(raw) != pin:
        raise ReadRefusal(f"{label}_pin_mismatch")
    try:
        obj = json.loads(raw, object_pairs_hook=unique_members)
        if not isinstance(obj, dict):
            raise ValueError("expected an object")
        if label == "challenge" and CANONICAL(obj) != raw:
            raise ValueError("expected a canonical challenge")
    except (TypeError, ValueError):
        raise ReadRefusal(f"{label}_structure_invalid") from None
    return obj


def reader_key(authority, scope):
    try:
        reader = bytes.fromhex(authority["publication_reader_key_hex"])
        writer = bytes.fromhex(authority["first_receipt_writer_key_hex"])
        expected = bytes.fromhex(json.loads(scope, object_pairs_hook=unique_members)["receipt_key_public_hex"])
        key = Ed25519PublicKey.from_public_bytes(reader)
    except (KeyError, TypeError, ValueError):
        raise ReadRefusal("authority_structure_invalid") from None
    if (authority.get("schema") != AUTHORITY_SCHEMA or authority.get("reader_role") != READER_ROLE
            or authority.get("checkpoint_scope_sha256") != DIGEST(scope) or writer != expected):
        raise ReadRefusal("authority_scope_mismatch")
    if reader == writer:
        raise ReadRefusal("read_role_alias")
    return key


def check_challenge(challenge, authority, checkpoint, verify_s):
    if (challenge.keys() != CHALLENGE_FIELDS or not isinstance(challenge["audit_id"], str)
            or not challenge["audit_id"] or not IS_DIGEST(challenge["nonce"])):
        raise ReadRefusal("challenge_structure_invalid")
    if (challenge["schema"] != CHALLENGE_SCHEMA or not isinstance(challenge["register_id"], str)
            or not challenge["register_id"] or challenge["register_id"] != authority.get("register_id")
            or challenge["scope_sha256"] != DIGEST(checkpoint["scope"])
            or challenge["first_checkpoint_sha256"] != checkpoint["first_pin"]):
        raise ReadRefusal("challenge_scope_mismatch")
    issued, expires = challenge["issued_s"], challenge["expires_s"]
    allowed = authority.get("allowed_read_window_seconds")
    if (any(type(value) is not int for value in (issued, expires, verify_s, allowed))
            or not (0 <= issued <= verify_s < expires and expires - issued <= allowed)):
        raise ReadRefusal("challenge_window_invalid")


def read_statement(proof, key):
    if proof is None:
        raise ReadRefusal("read_receipt_missing")
    try:
        document = json.loads(proof, object_pairs_hook=unique_members)
        if (not isinstance(proof, bytes) or not isinstance(document, dict)
                or document.keys() != {"statement", "signature"} or CANONICAL(document) != proof):
            raise ValueError("invalid receipt object")
        statement = document["statement"]
        if not isinstance(statement, dict) or statement.keys() != READ_FIELDS:
            raise ValueError("invalid receipt statement")
        key.verify(bytes.fromhex(document["signature"]), CANONICAL(statement))
    except InvalidSignature:
        raise ReadRefusal("read_signature_invalid") from None
    except (KeyError, TypeError, ValueError):
        raise ReadRefusal("read_structure_invalid") from None
    return statement


def verify_history(authority_raw, authority_pin, challenge_raw, challenge_pin, proof, current, verify_s, checkpoint):
    authority = pinned_object(authority_raw, authority_pin, "authority")
    key = reader_key(authority, checkpoint["scope"])
    challenge = pinned_object(challenge_raw, challenge_pin, "challenge")
    check_challenge(challenge, authority, checkpoint, verify_s)
    statement = read_statement(proof, key)
    if statement["domain"] != READ_DOMAIN or statement["register_id"] != challenge["register_id"]:
        raise ReadRefusal("read_scope_mismatch")
    if statement["challenge_sha256"] != challenge_pin:
        raise ReadRefusal("read_challenge_mismatch")
    read_s = statement["read_s"]
    if type(read_s) is not int or not challenge["issued_s"] <= read_s <= verify_s:
        raise ReadRefusal("read_window_invalid")
    if not isinstance(current, bytes) or DIGEST(current) != statement["current_sha256"]:
        raise ReadRefusal("read_snapshot_mismatch")
    return statement["current_sha256"]


def assess(authority, authority_pin, challenge, challenge_pin, proof, current, verify_s, checkpoint):
    try:
        current_pin = verify_history(authority, authority_pin, challenge, challenge_pin, proof,
                                     current, verify_s, checkpoint)
    except ReadRefusal as refusal:
        first = CHECKPOINT.assess(**checkpoint, current=None, current_pin=None, require_current=True)
        issues = (set(first["issues"]) - {"audit_history_required"}) | {str(refusal)}
        return {**first, "issues": sorted(issues), "read_verified": False, "read_history_sha256": None}

    result = CHECKPOINT.assess(**checkpoint, current=current, current_pin=current_pin, require_current=True)
    return {**result, "read_verified": True, "read_history_sha256": current_pin}

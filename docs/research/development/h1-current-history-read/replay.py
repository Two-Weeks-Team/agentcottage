"""Replay synthetic audit challenges over previously disclosed signed captures."""

import argparse
import json
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from read_gate import CHECKPOINT, assess


HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent / "h1-observation-checkpoint"
JOIN_PINS = HERE.parent / "h1-observer-cost-join/pins.json"
AUTHORITY = HERE / "authority.json"
CANONICAL, DIGEST = CHECKPOINT.canonical, CHECKPOINT.digest
REGISTRY = "synthetic-independent-register"


def synthetic_key(writer=False):
    phrase = (b"AgentCottage development checkpoint public fixture key v1" if writer else
              b"AgentCottage scoped audit read public fixture key v1")
    return Ed25519PrivateKey.from_private_bytes(bytes.fromhex(DIGEST(phrase)))


def challenge_bytes(name, scope, first_pin, wrong_first=False):
    return CANONICAL({
        "schema": "agentcottage.development.h1-audit-challenge.v1",
        "register_id": REGISTRY,
        "audit_id": f"development-audit-{name}",
        "nonce": DIGEST(f"synthetic-audit-challenge/{name}".encode()),
        "scope_sha256": DIGEST(scope),
        "first_checkpoint_sha256": "d" * 64 if wrong_first else first_pin,
        "issued_s": 100, "expires_s": 130,
    })


def proof_bytes(challenge, current, case):
    signed = {
        "domain": "agentcottage.development.h1-audit-register-read.v1",
        "register_id": "other-synthetic-register" if case.get("wrong_register") else REGISTRY,
        "challenge_sha256": DIGEST(challenge),
        "current_sha256": DIGEST(current),
        "read_s": case.get("read_s", 110),
    }
    signer = synthetic_key(writer=case.get("writer_key", False) or case.get("alias", False))
    signature = signer.sign(CANONICAL(signed)).hex()
    return CANONICAL({"statement": signed, "signature": signature})


def load_json(path):
    return json.loads(path.read_bytes())


def cost_views(folder):
    observed = load_json(folder / "cost.json")["meter"]
    rows = [
        {"nonce": row["nonce"], "run": row["run"], "channel": row["channel"], "request_sha256": row["request_sha256"],
         "outcome": row["event"]["outcome"], "arm": row["event"]["payer"], "units": row["units"]}
        for row in observed
    ]
    return {"meter": rows, "cost": rows}


def authority_variant(original, mode):
    if mode == "nested":
        prefix = b'{"metadata":{"role":"reader","role":"writer"},'
    elif mode == "same":
        prefix = b'{"reader_role":"synthetic-publication-route-observer",'
    else:
        prefix = b'{"reader_role":"unqualified-role",'
    return prefix + CANONICAL(json.loads(original))[1:]


def replay(root, authorization=False, structure=False):
    scope = (PRIOR / "scope.json").read_bytes()
    scopes = load_json(JOIN_PINS)["authority"]
    labels = {DIGEST(CANONICAL(pin)): label for label, pin in scopes.items()}
    checkpoints = load_json(PRIOR / "receipts.json")
    recorded = checkpoints["recorded_first"]
    first, first_pin = CANONICAL(recorded["first"]), recorded["first_expected_sha256"]
    capture = root / "complete"
    authority_raw = AUTHORITY.read_bytes()
    oracle_name = "oracle.json"
    if authorization:
        oracle_name = "authorization-oracle.json"
    if structure:
        oracle_name = "authority-structure-oracle.json"
    oracle = load_json(HERE / oracle_name)
    cases, inputs = {}, {}
    for name, case in oracle["cases"].items():
        authority = authority_raw
        if "authority_duplicate" in case:
            authority = authority_variant(authority, case["authority_duplicate"])
        if case.get("alias"):
            authority_fields = load_json(AUTHORITY)
            authority_fields["publication_reader_key_hex"] = authority_fields["first_receipt_writer_key_hex"]
            authority = CANONICAL(authority_fields)
        if case.get("wrong_role"):
            authority = CANONICAL({**json.loads(authority), "reader_role": "history-storage-maintainer"})
        challenge = challenge_bytes(name, scope, first_pin, case.get("wrong_first", False))
        if case.get("duplicate_challenge_key"):
            challenge = b'{"register_id":"other-synthetic-register",' + challenge[1:]
        described_challenge = challenge_bytes("fresh_quiet_read", scope, first_pin) if case.get("previous_challenge") else challenge
        read_current = CANONICAL(checkpoints[case["history"]]["current"]) if "history" in case else first
        current = first if case.get("supply_other_current") else read_current
        proof = None if case.get("missing") else proof_bytes(described_challenge, read_current, case)
        if case.get("noncanonical_proof"):
            proof += b" "
        authority_pin = "d" * 64 if case.get("wrong_authority_pin") else DIGEST(authority)
        challenge_pin = "d" * 64 if case.get("wrong_challenge_pin") else DIGEST(challenge)
        safety = {"source": case.get("source", "exact"), "grant": case.get("grant", "valid")}
        checkpoint = {
            "scope": scope, "first": first, "first_pin": first_pin, "labels": labels,
            "capture": capture, "bundle": scopes["recorded"], "views": cost_views(capture), "safety": safety,
        }
        result = assess(authority, authority_pin, challenge, challenge_pin, proof,
                        current, case.get("verify_s", 120), checkpoint)
        cases[name] = result
        inputs[name] = {
            "authority_sha256": authority_pin, "challenge": json.loads(challenge),
            "challenge_sha256": challenge_pin, "read_receipt": json.loads(proof) if proof else None,
            "received_history_sha256": DIGEST(current), "verify_s": case.get("verify_s", 120),
            "fixture_newer_conflict_sha256": (
                DIGEST(CANONICAL(checkpoints["later_conflict_keeps_first_replay"]["current"]))
                if case.get("hidden_conflict") else None
            ),
        }
        if authorization or structure:
            inputs[name].update(authority_raw_utf8=authority.decode(), challenge_raw_utf8=challenge.decode(),
                                proof_raw_utf8=proof.decode() if proof else None)
    label = "disclosed_synthetic_current_read_authorization" if authorization else "disclosed_synthetic_current_history_read"
    if structure:
        label = "disclosed_synthetic_current_read_authority_structure"
    return ({"scope": label, "observed_field_assignments": 0,
             "empirical_primary_credit": 0, "cases": cases}, inputs)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive_directory", type=Path)
    parser.add_argument("--receipts", type=Path)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--authorization", action="store_true", help="Replay the frozen role and encoding controls")
    modes.add_argument("--authority-structure", action="store_true", help="Replay the frozen duplicate authority controls")
    args = parser.parse_args()
    report, inputs = replay(args.archive_directory, authorization=args.authorization, structure=args.authority_structure)
    if args.receipts:
        args.receipts.write_text(json.dumps(inputs, sort_keys=True, indent=2) + "\n")
    print(json.dumps(report, sort_keys=True, indent=2))

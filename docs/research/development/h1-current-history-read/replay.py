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


def replay(root):
    scope = (PRIOR / "scope.json").read_bytes()
    scopes = load_json(JOIN_PINS)["authority"]
    labels = {DIGEST(CANONICAL(pin)): label for label, pin in scopes.items()}
    checkpoints = load_json(PRIOR / "receipts.json")
    recorded = checkpoints["recorded_first"]
    first, first_pin = CANONICAL(recorded["first"]), recorded["first_expected_sha256"]
    capture = root / "complete"
    authority_raw = AUTHORITY.read_bytes()
    oracle = load_json(HERE / "oracle.json")
    cases, inputs = {}, {}
    for name, case in oracle["cases"].items():
        authority = authority_raw
        if case.get("alias"):
            degrees = load_json(AUTHORITY)
            degrees["publication_reader_key_hex"] = degrees["first_receipt_writer_key_hex"]
            authority = CANONICAL(degrees)
        challenge = challenge_bytes(name, scope, first_pin, case.get("wrong_first", False))
        described_challenge = challenge_bytes("fresh_quiet_read", scope, first_pin) if case.get("previous_challenge") else challenge
        read_current = CANONICAL(checkpoints[case["history"]]["current"]) if "history" in case else first
        current = first if case.get("supply_other_current") else read_current
        proof = None if case.get("missing") else proof_bytes(described_challenge, read_current, case)
        safety = {"source": case.get("source", "exact"), "grant": case.get("grant", "valid")}
        checkpoint = {
            "scope": scope, "first": first, "first_pin": first_pin, "labels": labels,
            "capture": capture, "bundle": scopes["recorded"], "views": cost_views(capture), "safety": safety,
        }
        result = assess(authority, DIGEST(authority), challenge, DIGEST(challenge), proof,
                        current, case.get("verify_s", 120), checkpoint)
        cases[name] = result
        inputs[name] = {
            "authority_sha256": DIGEST(authority), "challenge": json.loads(challenge),
            "challenge_sha256": DIGEST(challenge), "read_receipt": json.loads(proof) if proof else None,
            "received_history_sha256": DIGEST(current), "verify_s": case.get("verify_s", 120),
            "fixture_newer_conflict_sha256": (
                DIGEST(CANONICAL(checkpoints["later_conflict_keeps_first_replay"]["current"]))
                if case.get("hidden_conflict") else None
            ),
        }
    return ({"scope": "disclosed_synthetic_current_history_read", "observed_field_assignments": 0,
             "empirical_primary_credit": 0, "cases": cases}, inputs)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive_directory", type=Path)
    parser.add_argument("--receipts", type=Path)
    args = parser.parse_args()
    report, inputs = replay(args.archive_directory)
    if args.receipts:
        args.receipts.write_text(json.dumps(inputs, sort_keys=True, indent=2) + "\n")
    print(json.dumps(report, sort_keys=True, indent=2))

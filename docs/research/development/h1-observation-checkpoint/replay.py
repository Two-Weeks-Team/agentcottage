"""Replay exact public synthetic receipts and the disclosed observer fixture."""

import argparse
from hashlib import sha256
import json
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from checkpoint import assess


HERE = Path(__file__).resolve().parent
OBSERVER_PINS = HERE.parent / "h1-observer-cost-join/pins.json"
SCENARIOS = {"recorded": "complete", "conditional_empty": "closed-empty-registry"}


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(value):
    return sha256(value).hexdigest()


def create_receipt(events, scope_sha256, bundles, corrupt=False):
    signer = Ed25519PrivateKey.from_private_bytes(
        sha256(b"AgentCottage development checkpoint public fixture key v1").digest()
    )
    entries = [
        {"sequence": sequence, "kind": "score_open"} if name == "score_open" else
        {"sequence": sequence, "kind": "capture", "bundle_sha256": digest(canonical(bundles[name]))}
        for sequence, name in enumerate(events, start=1)
    ]
    statement = {"domain": "agentcottage.development.h1-observation-receipt.v1",
                 "scope_sha256": scope_sha256, "entries": entries}
    signature = signer.sign(canonical(statement)).hex()
    if corrupt:
        signature = ("0" if signature[0] != "0" else "1") + signature[1:]
    receipt = {"statement": statement, "signature": signature}
    return canonical(receipt), receipt


def cost_views(capture):
    meter = json.loads((capture / "cost.json").read_bytes())["meter"]
    rows = [
        {"nonce": row["nonce"], "run": row["run"], "channel": row["channel"],
         "request_sha256": row["request_sha256"], "outcome": row["event"]["outcome"],
         "arm": row["event"]["payer"], "units": row["units"]}
        for row in meter
    ]
    return {"meter": rows, "cost": rows}


def replay(root, audit=False):
    scope = (HERE / "scope.json").read_bytes()
    inputs = OBSERVER_PINS.read_bytes()
    if digest(inputs) != json.loads(scope)["observer_input_pins_sha256"]:
        raise ValueError("pinned observer input index mismatch")
    bundles = json.loads(inputs)["authority"]
    names = {digest(canonical(bundle)): name for name, bundle in bundles.items()}
    oracle_name = "audit-oracle.json" if audit else "oracle.json"
    oracle = json.loads((HERE / oracle_name).read_bytes())
    cases, signed = {}, {}
    for name, case in oracle["cases"].items():
        case_scope = scope
        if case.get("foreign_capture_scope"):
            case_scope = canonical({**json.loads(scope), "scope_sha256": "1" * 64})
        first, first_doc = create_receipt(case["first"], "0" * 64 if case.get("wrong_scope") else digest(case_scope),
                                          bundles, case.get("corrupt_signature", False))
        first_pin = "0" * 64 if case.get("bad_pin") else digest(first)
        current = current_doc = current_pin = None
        if "current" in case:
            current, current_doc = create_receipt(case["current"], digest(case_scope), bundles, case.get("corrupt_current_signature", False))
            current_pin = digest(current)
        candidate = case["presented"]
        capture = root / SCENARIOS[candidate]
        evidence = {"source": case.get("source", "exact"), "grant": case.get("grant", "valid")}
        result = assess(case_scope, first, first_pin, current, current_pin, names, capture, bundles[candidate],
                        cost_views(capture), evidence, require_current=case.get("require_current", False))
        result["submitted"] = candidate
        cases[name] = result
        signed[name] = {"first": first_doc, "first_expected_sha256": first_pin, "current": current_doc,
                        "current_expected_sha256": current_pin}
    label = "disclosed_synthetic_checkpoint_audit" if audit else "disclosed_synthetic_observation_checkpoint"
    return ({"scope": label, "observed_field_assignments": 0,
             "empirical_primary_credit": 0, "cases": cases}, signed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive_directory", type=Path)
    parser.add_argument("--receipts", type=Path)
    parser.add_argument("--audit", action="store_true", help="Replay the frozen retrospective boundary controls")
    args = parser.parse_args()
    report, signed = replay(args.archive_directory, audit=args.audit)
    if args.receipts:
        args.receipts.write_text(json.dumps(signed, sort_keys=True, indent=2) + "\n")
    print(json.dumps(report, sort_keys=True, indent=2))

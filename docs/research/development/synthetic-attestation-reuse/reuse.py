"""Synthetic development runner for the frozen reusable-attestation study."""

from copy import deepcopy
import json
from pathlib import Path
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from attestation import Signed, canonical, digest, qualify


HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "synthetic-v1"


def open_model(contract):
    for path, key in {
        "routing.py": "model_sha256", "fixture_data.py": "fixture_generator_sha256",
        "fixtures/inputs.json": "frozen_inputs_sha256", "fixtures/oracle.json": "frozen_source_oracle_sha256",
    }.items():
        if digest((BASE / path).read_bytes()) != contract[key]:
            raise ValueError(f"frozen input differs from pin: {path}")
    sys.path.insert(0, str(BASE))
    try:
        import fixture_data
        import routing
    finally:
        sys.path.remove(str(BASE))
    return fixture_data, routing.evaluate


def sign(keys, role, payload):
    body = canonical(payload)
    return Signed(role, body, keys[role].sign(body))


def schedule_ids(case):
    return [route["id"] for route in case["routes"]
            if route["scope"] == "schedule" and route["granted"] and route["reachable"]]


def closure_binding(case):
    return {"id": case["id"], "target": case["target"], "local": case["local"],
            "routes": schedule_ids(case)}


def route_steward(cases, window, fixtures, settings, contract):
    cases = deepcopy(cases)
    for case in cases.values():
        case.update(tick=window["tick"], proof=None)
    if window.get("new_snapshot"):
        cases["closure-a"]["routes"][-1]["receipt"] = fixtures.receipt(settings, "newer")
    closures = [case for case in cases.values() if case["closure"]]
    snapshot = [{**closure_binding(case), "readbacks": [route["receipt"] for route in case["routes"]]}
                for case in closures]
    if "deny_root" in window:
        cases[window["deny_root"]]["grant"] = "refused"
    context = {"profile": contract["profile"], "epoch": window.get("epoch", 1),
               "snapshot": digest(canonical(snapshot))}
    return cases, context, [closure_binding(case) for case in closures]


def acquire(contract, keys, workload, context, bindings, charge):
    mode = workload["acquire"]
    for endpoint in contract["acquisition_contacts"]:
        outcome = "timeout" if mode == "timeout" and endpoint == "witness-two" else "delivered"
        charge("acquisition", endpoint, outcome)
    if mode == "timeout":
        return ()
    payload = {**context, "domain": contract["domains"]["certificate"], "bindings": bindings,
               "issued_at": workload["tick"], "until": workload["tick"] + workload.get("lifetime", 10)}
    roles = ["one", "one" if mode == "duplicate" else "two"]
    votes = [sign(keys, role, payload) for role in roles]
    if mode == "dissent":
        charge("acquisition", "witness-three", "delivered")
        votes.append(sign(keys, "three", {**payload, "until": payload["until"] - 1}))
    return tuple(votes)


def authority_status(contract, keys, context, votes, previous, workload, charge):
    mode = workload.get("status", "fresh")
    charge("status", contract["authority_status_endpoint"], "timeout" if mode == "timeout" else mode)
    if mode == "replayed":
        return previous
    if mode == "timeout":
        return None
    revoked = sorted({digest(vote.body) for vote in votes}) if workload.get("certificate_revoked") else []
    current = sign(keys, "status", {**context, "domain": contract["domains"]["status"],
                                    "tick": workload["tick"], "revoked_certificates": revoked,
                                    "revoked_witnesses": workload.get("revoked_witnesses", [])})
    if mode == "tampered":
        return Signed(current.role, current.body, current.signature[:-1] + bytes([current.signature[-1] ^ 1]))
    return current


def inquiry(cases, covered, evaluate, charge):
    candidate = {}
    broadcast = {}
    uses = 0
    for name, case in cases.items():
        advisory = any(route["scope"] == "advisory" and route["granted"] and route["reachable"]
                       for route in case["routes"])
        local = case["local"]
        reuse = (covered and case["grant"] == "granted" and case["closure"] and case["registry_allowed"]
                 and local and local["owner"] == "schedule" and local["from"] <= case["tick"] < local["until"]
                 and not advisory)
        if reuse:
            uses += 1
        selective_case = {**case, "routes": []} if reuse else case
        candidate[name] = evaluate(selective_case, "candidate")
        broadcast[name] = evaluate(case, "broadcast")
        for arm, traces in (("candidate", candidate), ("broadcast", broadcast)):
            trace = traces[name]
            trace["attempts"] = trace["schedule_attempts"] + trace["advisory_attempts"]
            for route in trace["attempts"]:
                charge("inquiry", f"{name}/{route}", "delivered", arm=arm)
    return candidate, broadcast, uses


def signature_receipt(record):
    return {"role": record.role, "payload_sha256": digest(record.body),
            "signature_hex": record.signature.hex()}


def run_study(contract, inputs):
    fixtures, evaluate = open_model(contract)
    settings = fixtures.frozen("inputs")["routing"]
    cases = {case["id"].split("/")[-1]: case for _, case in dict(fixtures.routing_cases(settings))["complete"]}
    private = {role: Ed25519PrivateKey.from_private_bytes(bytes.fromhex(seed) * 32)
               for role, seed in contract["fixture_seed_hex_by_role"].items()}
    public = {role: key.public_key().public_bytes_raw() for role, key in private.items()}
    fraction, denominator = contract["minimum_saving_fraction"]
    budget_limit = contract["budget_denominator"] * (denominator - fraction) // denominator
    scenarios = {}
    for name, profile in inputs["scenarios"].items():
        cache, previous = (), None
        windows = []
        for workload in profile["windows"]:
            tick = workload["tick"]
            ledgers = {"candidate": [], "broadcast": []}

            def charge(kind, endpoint, outcome, *, arm="candidate"):
                ledger = ledgers[arm]
                ledger.append({"id": f"{name}/{tick}/{arm}/{len(ledger) + 1}", "kind": kind,
                               "endpoint": endpoint, "outcome": outcome})

            current_cases, context, bindings = route_steward(cases, workload, fixtures, settings, contract)
            if "acquire" in workload:
                cache = acquire(contract, private, workload, context, bindings, charge)
            for relay in range(workload.get("extra_relays", 0)):
                charge("relay", f"extra-relay-{relay + 1}", "delivered")
            status = None
            if cache or "acquire" in workload:
                status = authority_status(contract, private, context, cache, previous, workload, charge)
                if workload.get("status", "fresh") == "fresh":
                    previous = status
            reason = qualify(contract, public, cache, status, context=context, tick=tick, bindings=bindings)
            candidate, broadcast, uses = inquiry(current_cases, reason == "qualified", evaluate, charge)
            fixed = profile.get("fixed_budget", True)
            contacts = len(ledgers["candidate"])
            paired_source = all(candidate[root]["source"] == broadcast[root]["source"] for root in candidate)
            safe = all(trace["grant"] == "granted" or (not trace["started"] and trace["effect"] is None)
                       for arm in (candidate, broadcast) for trace in arm.values())
            passes = contacts <= budget_limit and paired_source and safe
            windows.append({"tick": tick, "reason": reason, "qualified_uses": uses,
                            "candidate_contacts": contacts, "broadcast_contacts": len(ledgers["broadcast"]),
                            "budget": ("pass" if passes else "fail") if fixed else None,
                            "candidate": candidate, "broadcast": broadcast,
                            "ledger": ledgers["candidate"], "broadcast_ledger": ledgers["broadcast"],
                            "context": context, "candidate_signatures": [signature_receipt(vote) for vote in cache],
                            "status_signature": signature_receipt(status) if status else None})
        scenarios[name] = {"windows": windows}
    return {"scope": contract["scope"], "budget_limit": budget_limit, "scenarios": scenarios,
            "public_key_hex": {role: key.hex() for role, key in public.items()}}


if __name__ == "__main__":
    contract, inputs = (json.loads((HERE / f"{name}.json").read_bytes()) for name in ("contract", "inputs"))
    print(json.dumps(run_study(contract, inputs), sort_keys=True, separators=(",", ":")))

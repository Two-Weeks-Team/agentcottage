"""Frozen test cases for prospective registry assignment and observed delivery."""

from copy import deepcopy
import hashlib
import json
from pathlib import Path
import unittest

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from registry_condition import verify


CONTRACT = json.loads(Path(__file__).with_name("contract.json").read_bytes())


def raw(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def hash_object(value):
    return hashlib.sha256(raw(value)).hexdigest()


def key(name):
    return Ed25519PrivateKey.from_private_bytes(bytes([CONTRACT["role_fixture_seeds"][name]]) * 32)


def seal(role, payload, signer=None):
    packed = {"domain": CONTRACT["scope"], "role": role, "payload": payload}
    return {"payload": payload, "signature": key(signer or role).sign(raw(packed)).hex()}


def build(case, state):
    offered = {
        "complete": list(CONTRACT["roots"]), "intermittent": CONTRACT["intermittent_offered"], "unavailable": [],
    }[state]
    if case == "reregistered_balanced_pair":
        offered = ["closure-1", "closure-3"]
    roots = {name: {"routes": routes, "offered": name in offered,
                    "snapshot_sha256": hash_object([CONTRACT["plan"], name, "snapshot"]),
                    "reply_sha256": hash_object([CONTRACT["plan"], name, "current-reply"]) if name in offered else None}
             for name, routes in CONTRACT["roots"].items()}
    inventory = {"plan": CONTRACT["plan"], "profile": CONTRACT["profile"], "state": state, "roots": roots}
    inventory_pin = hash_object(inventory)
    target_roots = {
        "complete_all_reached": list(roots),
        "all_roots_skipped": [],
        "balanced_intermittent": ["closure-0", "closure-1"],
    }.get(case, ["closure-0"])

    sent = []
    receipts = []
    for index, root in enumerate(target_roots, start=1):
        attempt = {"root": root, "arm": "frozen_r21", "run": f"fixture-frozen-{state}-{root}",
                   "nonce": hash_object(["fixture-registry-request", state, root, index])}
        sent.append(attempt)
        entry = roots[root]
        receipts.append({**attempt, "outcome": "delivered" if entry["offered"] else "timeout",
                         "reply_sha256": entry["reply_sha256"],
                         "snapshot_sha256": entry["snapshot_sha256"] if entry["offered"] else None})

    if case == "unrecorded":
        receipts[0]["outcome"] = "unrecorded"
    if case == "observer_omission":
        receipts.clear()
    if case == "stale_or_conflicting_proof":
        receipts[0]["snapshot_sha256"] = hash_object(["different", "snapshot"])
    if case == "different_bound_run":
        receipts[0]["run"] = "another-assigned-run"
    if case == "duplicate_delivery":
        receipts.append(deepcopy(receipts[0]))
    if case == "changed_inventory_pin":
        inventory["roots"]["closure-0"]["snapshot_sha256"] = hash_object(["changed", "snapshot"])

    roster = {name: key(name).public_key().public_bytes_raw().hex() for name in CONTRACT["role_fixture_seeds"]}
    if case == "roles_share_key":
        roster["observer"] = roster["meter"]
    return (
        CONTRACT, inventory_pin, roster, seal("custodian", inventory),
        seal("meter", {"inventory_sha256": inventory_pin, "attempts": sent}),
        seal("observer", {"inventory_sha256": inventory_pin, "receipts": receipts},
             signer="meter" if case in {"bad_observer_signature", "roles_share_key"} else None),
    )


class RegistryConditionTests(unittest.TestCase):
    """Each case is registered below from the frozen literal oracle."""


def case_test(case, spec):
    def run(self):
        observed = verify(*build(case, spec["state"]))
        self.assertEqual([observed.get(field) for field in CONTRACT["oracle_fields"]], spec["expected"])
    return run


for case, spec in CONTRACT["cases"].items():
    setattr(RegistryConditionTests, f"test_{case}", case_test(case, spec))

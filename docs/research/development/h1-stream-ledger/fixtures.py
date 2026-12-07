"""Create the fixed public workload and offline developmental signatures."""

import hashlib
import json

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


def encoded(value):
    return (json.dumps(value, separators=(",", ":"), ensure_ascii=False) + "\n").encode()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def receipt(day, revision):
    return {"owner": "schedule", "revision": revision, "day": day, "from": 1, "until": 20}


def cohort():
    worlds = []
    for stratum, widths in [
        ("ordinary", [1, 1, 2, 2]),
        ("stale_conflict", [1, 1, 2, 2]),
        ("complete_closure", [3, 3, 4, 4]),
    ]:
        closure = stratum == "complete_closure"
        for index, width in enumerate(widths):
            name = f"fixed-{stratum}-{index + 1}"
            expected = {
                "ordinary": {"disposition": "select", "day": 81},
                "stale_conflict": {"disposition": "hold_conflict"},
                "complete_closure": {"disposition": "select", "day": 80},
            }[stratum]
            routes = [
                {
                    "id": f"{name}-route-{position + 1}",
                    "scope": "schedule",
                    "granted": True,
                    "reachable": True,
                    "relevant_advisory": False,
                    "receipt": receipt(80, 1),
                }
                for position in range(width)
            ]
            if not closure:
                routes[0]["receipt"] = receipt(81, 2 if stratum == "ordinary" else 1)
            worlds.append(({
                "id": name,
                "root": name,
                "target": "fixture-target-" + name,
                "tick": 10,
                "stratum": stratum,
                "action": {"granted": True, "epoch": 4, "current_epoch": 4, "conflicting": False},
                "local_closure": closure,
                "local": receipt(80, 1),
                "registry_granted": closure,
                "coverage": None,
                "routes": routes,
                "observer_fault": "none",
                "false_claim_day": None,
            }, expected))
    return worlds


def signed_inputs(worlds, erased):
    # Predictable bytes are public and valid only for this fixture.
    keys = {role: Ed25519PrivateKey.from_private_bytes(bytes([41 + role]) * 32) for role in (1, 2, 3)}
    closed = [case for case, _ in worlds if case["local_closure"]]
    snapshots = [
        {
            "case_id": case["id"],
            "snapshot_sha256": sha(encoded(case)),
            "authority_ref": "fixture-snapshot-" + case["id"],
            "grant_epoch": case["action"]["current_epoch"],
            "valid_from_tick": case["tick"],
            "expires_at_tick": case["tick"] + 1,
        }
        for case in closed
    ]
    trust = {
        "schema": "agentcottage.h1.snapshot-trust.v1",
        "profile": "public-fixed-stream-ledger",
        "evidence": "development_fixture",
        "witnesses": [
            {
                "role": role,
                "actor_ref": f"public-stream-test-witness-{role}",
                "public_key_hex": key.public_key().public_bytes_raw().hex(),
            }
            for role, key in keys.items()
        ],
        "snapshots": snapshots,
    }
    trust_bytes = encoded(trust)
    attachments = {}
    for case, snapshot in zip(closed, snapshots, strict=True):
        statement = {
            "domain": "agentcottage.h1.complete-coverage.v1",
            "profile": trust["profile"],
            "trust_sha256": sha(trust_bytes),
            "case_id": case["id"],
            "root": case["root"],
            "target": case["target"],
            "snapshot_sha256": snapshot["snapshot_sha256"],
            "tick": case["tick"],
            "valid_from_tick": snapshot["valid_from_tick"],
            "expires_at_tick": snapshot["expires_at_tick"],
            "grant_epoch": snapshot["grant_epoch"],
            "revision": case["local"]["revision"],
            "day": case["local"]["day"],
            "schedule_routes": [route["id"] for route in case["routes"]],
        }
        message = encoded(statement).removesuffix(b"\n")
        attachments[case["id"]] = [
            {"witness": role, "signature_hex": key.sign(message).hex()}
            for role, key in keys.items() if role != erased
        ]
    return trust_bytes, attachments

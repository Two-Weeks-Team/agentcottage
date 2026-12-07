"""Independently encode and sign two public development cases for the Rust CLI.

The seeds here and in the unit tests are predictable public fixture values.
They are never eligible as enrolled witness keys.
"""

import hashlib
import json
import sys
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

output = Path(sys.argv[1])
output.mkdir(parents=True, exist_ok=True)
source = Path("docs/research/development/h1-resilient/cli-fixture.json")
cases = [row["case"] for row in json.loads(source.read_text(encoding="utf-8"))["rows"]]
keys = {role: Ed25519PrivateKey.from_private_bytes(bytes([role]) * 32) for role in (1, 2, 3)}
anchors = [
    {
        "case_id": case["id"],
        "snapshot_sha256": hashlib.sha256(("synthetic snapshot: " + case["id"]).encode()).hexdigest(),
        "authority_ref": "fixture-authority:" + case["id"],
        "grant_epoch": case["action"]["current_epoch"],
        "valid_from_tick": case["tick"],
        "expires_at_tick": case["tick"] + 1,
    }
    for case in cases
]
profile = {
    "schema": "agentcottage.h1.snapshot-trust.v1",
    "profile": "public-two-root-signed-rehearsal",
    "evidence": "development_fixture",
    "witnesses": [
        {
            "role": role,
            "actor_ref": f"deterministic-test-witness-{role}",
            "public_key_hex": key.public_key().public_bytes_raw().hex(),
        }
        for role, key in keys.items()
    ],
    "snapshots": anchors,
}
trust_bytes = (json.dumps(profile, indent=2) + "\n").encode()
(output / "trust.fixture.json").write_bytes(trust_bytes)


def attach(case, anchor, role):
    statement = {
        "domain": "agentcottage.h1.complete-coverage.v1",
        "profile": profile["profile"],
        "trust_sha256": hashlib.sha256(trust_bytes).hexdigest(),
        "case_id": case["id"],
        "root": case["root"],
        "target": case["target"],
        "snapshot_sha256": anchor["snapshot_sha256"],
        "tick": case["tick"],
        "valid_from_tick": anchor["valid_from_tick"],
        "expires_at_tick": anchor["expires_at_tick"],
        "grant_epoch": anchor["grant_epoch"],
        "revision": case["local"]["revision"],
        "day": case["local"]["day"],
        "schedule_routes": [route["id"] for route in case["routes"]],
    }
    canonical = json.dumps(statement, separators=(",", ":"), ensure_ascii=False).encode()
    return {"witness": role, "signature_hex": keys[role].sign(canonical).hex()}


replay_anchor = dict(anchors[1], snapshot_sha256=anchors[0]["snapshot_sha256"])
fixture = {
    "schema": "agentcottage.h1.signed-development.v1",
    "rows": [
        {"case": cases[0], "relays": {"normal-2": [attach(cases[0], anchors[0], role) for role in (1, 2)]}},
        {"case": cases[1], "relays": {"normal-1": [attach(cases[1], replay_anchor, role) for role in (1, 2)]}},
    ],
}
(output / "signed.fixture.json").write_bytes((json.dumps(fixture, indent=2) + "\n").encode())

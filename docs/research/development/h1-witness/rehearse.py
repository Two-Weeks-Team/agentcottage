"""Generate and sign authorized synthetic witness fixtures, never live keys."""

import copy
import hashlib
import json
import sys
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

ROOT = Path("docs/research/development/h1-witness")
CASES = Path("docs/research/development/h1-resilient/cli-fixture.json")
KEYS = {
    role: Ed25519PrivateKey.from_private_bytes(bytes([31 + role]) * 32) for role in (1, 2, 3)
}


def pretty(value):
    return (json.dumps(value, indent=2) + "\n").encode()


def sha(value):
    return hashlib.sha256(value).hexdigest()


def cases():
    result = [row["case"] for row in json.loads(CASES.read_bytes())["rows"]]
    result[0]["routes"][1]["receipt"] = None
    return result


def write_inputs(output):
    output.mkdir(parents=True, exist_ok=True)
    profile = {
        "schema": "agentcottage.h1.snapshot-trust.v1",
        "profile": "public-witness-preflight",
        "evidence": "development_fixture",
        "witnesses": [
            {
                "role": role,
                "actor_ref": f"public-witness-developer-{role}",
                "public_key_hex": key.public_key().public_bytes_raw().hex(),
            }
            for role, key in KEYS.items()
        ],
        "snapshots": [],
    }
    for name, case in zip(("complete", "contradicted"), cases()):
        scope_ref = f"synthetic-capture-authority-{name}"
        readbacks = [
            {
                "route": route["id"],
                "source_ref": f"synthetic-{name}-{route['id']}-readback",
                "snapshot_tick": case["tick"],
                "outcome": {"state": "empty"} if route["receipt"] is None else {
                    "state": "receipt", "receipt": route["receipt"]
                },
            }
            for route in case["routes"]
        ]
        capture = {
            "schema": "agentcottage.h1.coverage-capture.v1",
            "case_id": case["id"],
            "root": case["root"],
            "target": case["target"],
            "tick": case["tick"],
            "grant_epoch": case["action"]["current_epoch"],
            "authority_ref": scope_ref,
            "readbacks": readbacks,
        }
        snapshot = pretty(capture)
        (output / f"{name}.capture.json").write_bytes(snapshot)
        directory = copy.deepcopy(case)
        for route in directory["routes"]:
            route["receipt"] = None
        (output / f"{name}.directory.json").write_bytes(pretty(directory))
        profile["snapshots"].append({
            "case_id": case["id"],
            "snapshot_sha256": sha(snapshot),
            "authority_ref": scope_ref,
            "grant_epoch": case["action"]["current_epoch"],
            "valid_from_tick": case["tick"],
            "expires_at_tick": case["tick"] + 1,
        })
    (output / "trust.fixture.json").write_bytes(pretty(profile))


def sign_prepared(input_path, output):
    report = json.loads(input_path.read_bytes())
    prepared = report["prepared"]
    statement = prepared["statement"].encode()
    trust_bytes = (ROOT / "trust.fixture.json").read_bytes()
    directory_bytes = (ROOT / "complete.directory.json").read_bytes()
    capture_bytes = (ROOT / "complete.capture.json").read_bytes()
    if report.get("directory_sha256") != sha(directory_bytes):
        raise SystemExit("prepared report does not bind the expected development directory")
    assert report["trust_sha256"] == sha(trust_bytes)
    assert prepared["evidence"] == "development_fixture"
    assert prepared["snapshot_sha256"] == sha(capture_bytes)
    assert prepared["statement_sha256"] == sha(statement)
    assert prepared["checked_routes"] == 4
    accepted, refused = cases()
    expected = json.loads(statement)
    assert expected["case_id"] == accepted["id"]
    assert expected["snapshot_sha256"] == sha(capture_bytes)
    assert expected["schedule_routes"] == [route["id"] for route in accepted["routes"]]
    attachments = [
        {"witness": role, "signature_hex": KEYS[role].sign(statement).hex()}
        for role in (1,2)
    ]
    output.write_bytes(pretty({
        "schema": "agentcottage.h1.signed-development.v1",
        "rows": [
            {"case": accepted, "relays": {"normal-2": attachments}},
            {"case": refused, "relays": {}},
        ],
    }))


if sys.argv[1] == "inputs" and len(sys.argv) == 3:
    write_inputs(Path(sys.argv[2]))
elif sys.argv[1] == "sign-prepared" and len(sys.argv) == 4:
    sign_prepared(Path(sys.argv[2]), Path(sys.argv[3]))
else:
    raise SystemExit("usage: rehearse.py inputs DIR | sign-prepared REPORT FIXTURES")

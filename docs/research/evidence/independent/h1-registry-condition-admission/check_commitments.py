"""Independent public development probes for reached versus unrealized supply."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import subprocess
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

COMMAND = "score-h1-crossed-condition-admitted-development"
FILES = (
    "plan", "oracle", "runs", "roster", "cost", "scope", "observations",
    "source-scope", "broker", "source",
)
VARIANTS = ("changed_reached", "changed_uncontacted", "duplicate_root")


def hash_bytes(data):
    return hashlib.sha256(data).hexdigest()


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()


def signed_variant(inventory, pins):
    key = Ed25519PrivateKey.from_private_bytes(b"\x0b" * 32)
    message = {
        "domain": "agentcottage.h1.registry-inventory-signature.v1",
        "role": "custodian",
        "plan_sha256": pins["plan"],
        "roster_sha256": pins["roster"],
        "broker_cell_sha256": pins["broker"],
        "item_sha256": hash_bytes(encode(inventory)),
    }
    return encode({"inventory": inventory, "signature": key.sign(encode(message)).hex()})


def changed_inventory(original, mode):
    inventory = deepcopy(original)
    roots = {row["root"]: row for row in inventory["roots"]}
    reached = "public-closure-0"
    uncontacted = "public-closure-1"
    if mode == "duplicate_root":
        roots[uncontacted]["root"] = reached
    else:
        target = reached if mode == "changed_reached" else uncontacted
        roots[target]["available_claim_sha256"] = "42" * 32
    return inventory


def scored_cell(body):
    cell, = (cell for cell in body["report"]["cells"] if cell["arms"])
    return cell


def checked_report(mode, result, original):
    if mode == "duplicate_root":
        assert result.returncode == 2 and not result.stdout
        assert b"requires the four frozen closure directories" in result.stderr
        return None
    assert result.returncode == 1 and not result.stderr
    body = json.loads(result.stdout)
    for section in ("coverage", "source", "submitted_ledger"):
        assert body[section] == original[section]
    assert body["coverage"]["confirmed_attempts"] == 94
    row = scored_cell(body)
    previous = scored_cell(original)
    assert row["arms"] == previous["arms"]
    profile, = body["condition"]["profiles"]
    assert profile["observed_registry_attempts"] == 1
    assert profile["uncontacted_roots"] == [
        "public-closure-1", "public-closure-2", "public-closure-3",
    ]
    if mode == "changed_reached":
        assert row["disposition"] == "inconclusive" and not row["compared"]
        assert [issue["kind"] for issue in profile["issues"]] == ["registry_reply_mismatch"]
    else:
        assert body["report"] == original["report"]
        assert body["condition"] == original["condition"]
        assert row["disposition"] == "passed"
    return {
        "confirmed_attempts": body["coverage"]["confirmed_attempts"],
        "compared": len(row["compared"]),
        "disposition": row["disposition"],
        "registry": profile,
    }


def main():
    binary, reference, out = (Path(arg).resolve() for arg in sys.argv[1:])
    out.mkdir()
    matching = reference / "matching-registry" / "condition"
    original = json.loads((matching / "stdout.json").read_bytes())
    signed_inventory = (reference / "assigned-inventory.json").read_bytes()
    inventory = json.loads(signed_inventory)["inventory"]
    paths = {name: matching / f"{name}.json" for name in FILES}
    pins = {name: hash_bytes(path.read_bytes()) for name, path in paths.items()}
    assert signed_variant(inventory, pins) == signed_inventory
    initial_argv = [str(binary), COMMAND]
    for name, path in paths.items():
        initial_argv.extend((str(path), pins[name]))
    records = {}
    for mode in VARIANTS:
        data = signed_variant(changed_inventory(inventory, mode), pins)
        path = out / f"{mode}.inventory.json"
        path.write_bytes(data)
        result = subprocess.run(
            [*initial_argv, str(path), hash_bytes(data)], capture_output=True,
            check=False, timeout=15,
        )
        (out / f"{mode}.stdout.json").write_bytes(result.stdout)
        (out / f"{mode}.stderr.log").write_bytes(result.stderr)
        report = checked_report(mode, result, original)
        records[mode] = {
            "exit": result.returncode,
            "inventory_sha256": hash_bytes(data),
            "stdout_sha256": hash_bytes(result.stdout),
            "stderr_sha256": hash_bytes(result.stderr),
            "report": report,
        }
    summary = {"scope": "public_development_review", "original_inputs": pins, "controls": records}
    (out / "controls.json").write_bytes(encode(summary) + b"\n")


if __name__ == "__main__":
    main()

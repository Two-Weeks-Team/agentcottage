"""Reconcile disclosed registry receipts against a fixed public inventory."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

LABELS = ("plan", "oracle", "runs", "roster", "cost", "scope", "observations",
          "source-scope", "broker", "source")
LEGACY = "score-h1-crossed-source-admitted-development"
CONDITION = "score-h1-crossed-condition-admitted-development"
DOMAIN = "agentcottage.h1.registry-inventory-signature.v1"


def encode(payload):
    return json.dumps(payload, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(contents):
    return sha256(contents).hexdigest()


def seal(inputs, inventory):
    context = {"domain": DOMAIN, "role": "custodian", "plan_sha256": digest(inputs["plan"]),
               "roster_sha256": digest(inputs["roster"]), "broker_cell_sha256": digest(inputs["broker"]),
               "item_sha256": digest(encode(inventory))}
    key = Ed25519PrivateKey.from_private_bytes(bytes([11]) * 32)
    assert key.public_key().public_bytes_raw().hex() == json.loads(inputs["roster"])["custodian"]["public_key_hex"]
    return encode({"inventory": inventory, "signature": key.sign(encode(context)).hex()})


def run(binary, folder, command, inputs):
    folder.mkdir()
    argv = [str(binary), command]
    for name, data in inputs.items():
        path = folder / f"{name}.json"
        path.write_bytes(data)
        argv += [str(path), digest(data)]
    result = subprocess.run(argv, capture_output=True, timeout=15, check=False)
    (folder / "exit.txt").write_text(f"{result.returncode}\n")
    (folder / "stdout.json").write_bytes(result.stdout)
    (folder / "stderr.log").write_bytes(result.stderr)
    return result


def present_cell(output):
    cell, = [row for row in output["report"]["cells"] if row["arms"]]
    return cell


def main():
    binary, source_archive, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    scenarios = {}
    historical_receipts = {}
    with tarfile.open(source_archive, "r:gz") as archive:
        for name in ("matching-registry", "stale-registry", "unrecorded-registry"):
            scenarios[name] = {label: archive.extractfile(f"{name}/admitted/{label}.json").read()
                               for label in LABELS}
            historical_receipts[name] = tuple(archive.extractfile(f"{name}/admitted/{label}").read()
                                              for label in ("exit.txt", "stdout.json", "stderr.log"))

    matching = scenarios["matching-registry"]
    directories = {row["root"]: row["directory_sha256"]
                   for row in json.loads(matching["cost"])["assignments"]}
    inventory = {"schema": "agentcottage.h1.registry-inventory-development.v1",
                 "oracle_sha256": digest(matching["oracle"]), "endpoint": "registry", "roots": []}
    for root in json.loads(matching["plan"])["closure"]:
        claim = {"case_id": root["id"], "tick": 10, "revision": 1, "day": 80,
                 "route_ids": root["schedule_endpoints"]}
        inventory["roots"].append({"root": root["id"], "directory_sha256": directories[root["id"]],
                                   "available_claim_sha256": digest(encode(claim)), "unavailable": "timeout"})
    signed = seal(matching, inventory)
    (output / "assigned-inventory.json").write_bytes(signed)
    overview = {}
    for name, inputs in scenarios.items():
        folder = output / name
        folder.mkdir()
        assert seal(inputs, inventory) == signed
        historical = run(binary, folder / "source-only", LEGACY, inputs)
        assert historical.returncode == 1 and not historical.stderr
        assert (f"{historical.returncode}\n".encode(), historical.stdout,
                historical.stderr) == historical_receipts[name]
        old = json.loads(historical.stdout)
        expected_count = 97 if name == "stale-registry" else 94
        assert old["coverage"]["confirmed_attempts"] == expected_count
        guarded = run(binary, folder / "condition", CONDITION, {**inputs, "inventory": signed})
        assert guarded.returncode == 1 and not guarded.stderr, (name, guarded.returncode, guarded.stderr[:300])
        new = json.loads(guarded.stdout)
        cell = present_cell(new)
        (condition,) = new["condition"]["profiles"]
        assert new["coverage"] == old["coverage"] and new["source"] == old["source"]
        assert condition["planned_roots"] == sorted(row["root"] for row in inventory["roots"])
        assert condition["observed_registry_attempts"] == 1
        assert condition["uncontacted_roots"] == ["public-closure-1", "public-closure-2", "public-closure-3"]
        assert cell["arms"] == present_cell(old)["arms"]
        expected_issue = {"matching-registry": None, "stale-registry": "registry_reply_mismatch",
                          "unrecorded-registry": "unresolved_delivery"}[name]
        assert [issue["kind"] for issue in condition["issues"]] == ([expected_issue] if expected_issue else [])
        assert cell["disposition"] == ("inconclusive" if expected_issue else "passed")
        if expected_issue:
            assert not cell["compared"]
        else:
            assert new["report"] == old["report"]
        overview[name] = {"charged": expected_count, "before": present_cell(old)["disposition"],
                          "after": cell["disposition"], "condition_issue": expected_issue}

    checks = ("wrong-oracle", "wrong-directory", "incomplete-inventory", "damaged-signature")
    for name in checks:
        invalid = deepcopy(inventory)
        if name == "wrong-oracle":
            invalid["oracle_sha256"] = "a" * 64
        elif name == "wrong-directory":
            invalid["roots"][0]["directory_sha256"] = "b" * 64
        elif name == "incomplete-inventory":
            invalid["roots"].pop()
        envelope = seal(matching, invalid)
        if name == "damaged-signature":
            altered = json.loads(envelope)
            altered["signature"] = "0" * 128
            envelope = encode(altered)
        result = run(binary, output / name, CONDITION, {**matching, "inventory": envelope})
        assert result.returncode == 2 and not result.stdout and b"registry inventory" in result.stderr, name
    overview["refused"] = list(checks)
    (output / "summary.json").write_bytes(encode(overview) + b"\n")
    print(encode(overview).decode())


if __name__ == "__main__":
    main()

"""Require startup freshness even when the signed inventory matches the literal claim."""

import json
from pathlib import Path
import sys
import tarfile

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from replay import CONDITION, LABELS, LEGACY, digest, encode, present_cell, run, seal


def registry_process(source):
    process, = [row for row in source["processes"]
                if row["run"].endswith(".frozen_r21.public-closure-0")]
    return process


def sign_source(inputs, source):
    context = {"domain": "agentcottage.h1.source-capture-signature.v1", "role": "process_observer",
               "plan_sha256": digest(inputs["plan"]), "roster_sha256": digest(inputs["source-scope"]),
               "broker_cell_sha256": digest(inputs["observations"]),
               "item_sha256": digest(encode(source["processes"]))}
    key = Ed25519PrivateKey.from_private_bytes(bytes([53]) * 32)
    source["signature"] = key.sign(encode(context)).hex()
    return encode(source)


def main():
    binary, phase_archive, original_archive, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    overview = {}
    failures = []
    with tarfile.open(original_archive, "r:gz") as archive:
        inventory_template = json.load(archive.extractfile("assigned-inventory.json"))["inventory"]
    with tarfile.open(phase_archive, "r:gz") as archive:
        for name, scenario, charge, expected in (
            ("custodian-pinned-stale", "stale-registry", 97, "registry_claim_not_current"),
            ("missing-startup", "matching-registry", 94, "registry_freshness_unverified"),
        ):
            inputs = {label: archive.extractfile(f"{scenario}/admitted/{label}.json").read() for label in LABELS}
            source = json.loads(inputs["source"])
            process = registry_process(source)
            envelope = json.loads(process["reads"][0]["envelope_json"])
            frame = json.loads(envelope["frame_json"])
            claim_bytes = frame["reply"]["claim_json"].encode()
            inventory = json.loads(encode(inventory_template))
            row, = [row for row in inventory["roots"] if row["root"] == "public-closure-0"]
            row["available_claim_sha256"] = digest(claim_bytes)
            if name == "missing-startup":
                process["interface"] = "common_adapter"
                del process["frozen"]
                inputs["source"] = sign_source(inputs, source)

            group = output / name
            group.mkdir()
            unguarded = run(binary, group / "source-only", LEGACY, inputs)
            assert unguarded.returncode == 1 and not unguarded.stderr
            prior = json.loads(unguarded.stdout)
            assert present_cell(prior)["disposition"] == "passed"
            guarded = run(binary, group / "condition", CONDITION, {**inputs, "inventory": seal(inputs, inventory)})
            assert guarded.returncode == 1 and not guarded.stderr
            result = json.loads(guarded.stdout)
            assert result["coverage"]["confirmed_attempts"] == charge
            assert result["coverage"] == prior["coverage"] and result["source"] == prior["source"]
            cell = present_cell(result)
            assert cell["arms"] == present_cell(prior)["arms"]
            profile, = result["condition"]["profiles"]
            assert profile["observed_registry_attempts"] == 1 and len(profile["uncontacted_roots"]) == 3
            issues = [issue["kind"] for issue in profile["issues"]]
            if cell["disposition"] != "inconclusive" or cell["compared"] or issues != [expected]:
                failures.append((name, cell["disposition"], issues))
            overview[name] = {"retained_charges": charge, "disposition": cell["disposition"], "issue": expected}
    assert not failures, failures
    (output / "summary.json").write_bytes(encode(overview) + b"\n")
    print(encode(overview).decode())


if __name__ == "__main__":
    main()

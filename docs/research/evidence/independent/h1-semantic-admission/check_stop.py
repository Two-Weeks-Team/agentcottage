"""Check whether H1 broadcast stopping is tied to the unrecorded inquiry."""

import importlib.util
import json
from pathlib import Path
import subprocess
import sys


def verify(binary, output, probe):
    spec = importlib.util.spec_from_file_location("public_h1_fixture", probe)
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    encode, pin = fixture.encode, fixture.pin
    plan, oracle = fixture.directory()
    roles = {
        role: {"actor_ref": f"fixture-{role}", "public_key_hex": key.public_key().public_bytes_raw().hex()}
        for role, key in fixture.KEYS.items()
    }
    roster = {
        "schema": "agentcottage.h1.physical-cost-roster-development.v1",
        "plan_sha256": pin(plan), "oracle_sha256": pin(oracle), "attempt_nonce": "8e" * 32, **roles,
    }
    pair = ("schedule_broadcast", "public-closure-0")

    def run(label, prefix):
        runs, evidence = fixture.captured(plan, oracle, [("complete", 1, 0)], meter_version=2)
        cell, = runs["cells"]
        policy = next(row for row in cell["policy"]["rows"] if (row["arm"], row["root"]) == pair)
        contacts = policy["attempts"]
        assert len(contacts) == 3
        first = contacts[0]["id"]
        policy["attempts"] = contacts[:prefix]
        fixture.remove_costs(cell, evidence, {contact["id"] for contact in contacts[prefix:]})
        next(row for row in cell["meter"]["requests"] if row["id"] == first)["outcome"] = "unrecorded"
        next(row for row in evidence["meter"] if row["event"]["id"] == first)["event"]["outcome"] = "unrecorded"
        cell["outcomes"] = [row for row in cell["outcomes"] if (row["arm"], row["root"]) != pair]

        common = {
            "domain": "agentcottage.h1.physical-cost-signature.v2",
            "plan_sha256": pin(plan), "roster_sha256": pin(roster), "broker_cell_sha256": pin(runs),
        }
        payloads = {
            "custodian": evidence["assignments"], "launcher": evidence["launches"],
            "meter": {"meter": evidence["meter"], "allocation_pins": evidence["allocation_pins"]},
        }
        evidence["signatures"] = {
            role: fixture.KEYS[role].sign(encode({**common, "role": role, "item_sha256": pin(payload)})).hex()
            for role, payload in payloads.items()
        }
        folder = output / label
        folder.mkdir()
        args = [str(binary), "score-h1-crossed-authenticated-costs-development"]
        pins = {}
        for name, document in zip(("plan", "oracle", "runs", "roster", "evidence"), (plan, oracle, runs, roster, evidence)):
            path = folder / f"{name}.json"
            path.write_bytes(encode(document))
            pins[name] = pin(document)
            args.extend((str(path), pins[name]))
        result = subprocess.run(args, capture_output=True, check=False, timeout=12)
        (folder / "stdout.json").write_bytes(result.stdout)
        (folder / "stderr.log").write_bytes(result.stderr)
        (folder / "exit.txt").write_text(f"{result.returncode}\n")
        meter = {row["id"]: row for row in cell["meter"]["requests"]}
        broadcast_contacts = sum(row["payer"] == pair[0] for row in meter.values())
        assert broadcast_contacts == 23 + prefix
        facts = {
            "signed_input_sha256": pins,
            "broadcast_contacts_in_meter": broadcast_contacts,
            "observed_prefix": [{**contact, "outcome": meter[contact["id"]]["outcome"]}
                                for contact in policy["attempts"]],
            "scorer_exit": result.returncode,
        }
        if result.returncode == 2:
            assert not result.stdout
            return {**facts, "diagnostic": result.stderr.decode().strip()}
        assert result.returncode == 1 and not result.stderr
        report = json.loads(result.stdout)["report"]
        assert len(report["cells"]) == 144
        first_cell = report["cells"][0]
        broadcast = first_cell["arms"]["schedule_broadcast"]
        return {
            **facts, "status": first_cell["disposition"], "reason": first_cell["reason"],
            "broadcast_contacts_reported": broadcast["charged"],
            "unresolved_ids": broadcast["source_unresolved_ids"], "paired_comparisons": first_cell["compared"],
        }

    output.mkdir()
    valid = run("first-unrecorded-and-stop", 1)
    assert valid["status"] == "inconclusive" and valid["broadcast_contacts_reported"] == 24
    assert valid["unresolved_ids"] == [pair[1]] and not valid["paired_comparisons"]
    continued = run("continued-after-unrecorded", 2)
    if continued["scorer_exit"] != 2:
        assert continued["broadcast_contacts_reported"] == 25
    return {
        "scope": "public development fixture for first-fault stopping",
        "stop_causality_checked": continued["scorer_exit"] == 2,
        "valid_stopped_prefix": valid,
        "continued": continued,
    }


if __name__ == "__main__":
    binary, output, probe = (Path(value).resolve() for value in sys.argv[1:])
    print(json.dumps(verify(binary, output, probe), indent=2, sort_keys=True))

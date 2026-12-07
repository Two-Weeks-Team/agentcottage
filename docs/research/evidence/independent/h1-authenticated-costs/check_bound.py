"""Check the fixed H1 contact bound separately from an unrecorded reply."""

from copy import deepcopy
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
    runs, evidence = fixture.captured(plan, oracle, [("complete", 1, 0)], gaps=True)
    cell, = runs["cells"]
    retry, = [row for row in evidence["launches"] if row["retry_of"] is not None]
    index = evidence["launches"].index(retry)
    meter = evidence["meter"][index]
    assert meter["event"]["id"] == retry["id"] == cell["meter"]["requests"][index]["id"]
    meter["event"]["outcome"] = "timeout"
    cell["meter"]["requests"][index]["outcome"] = "timeout"
    extra = deepcopy(retry)
    extra.update(id="fixture-third-preparation", retry_of=retry["id"])
    request = json.loads(retry["request_json"])
    request.update(sequence=3, nonce="fe" * 32)
    extra["request_json"] = encode(request).decode()
    third = deepcopy(meter)
    third.update(nonce=request["nonce"], request_sha256=pin(request))
    third["event"].update(id=extra["id"], attempt=3, outcome="delivered")
    evidence["launches"].insert(index + 1, extra)
    evidence["meter"].insert(index + 1, third)
    cell["meter"]["requests"].insert(index + 1, dict(third["event"]))
    cell["allocation"]["rows"].insert(index + 1, {"request_id": extra["id"], "beneficiaries": ["candidate"]})
    evidence["allocation_pins"][0]["sha256"] = pin(cell["allocation"])
    roster = {
        "schema": "agentcottage.h1.physical-cost-roster-development.v1",
        "plan_sha256": pin(plan), "oracle_sha256": pin(oracle), "attempt_nonce": "ab" * 32,
        **{role: {"actor_ref": "public-cost-" + role, "public_key_hex": key.public_key().public_bytes_raw().hex()}
           for role, key in fixture.KEYS.items()},
    }

    def run(name, missing):
        data, capture = deepcopy(runs), deepcopy(evidence)
        if missing:
            first = next(row["event"] for row in capture["meter"]
                         if row["event"]["payer"] == "candidate" and row["event"]["kind"] == "schedule")
            copy = next(row for row in data["cells"][0]["meter"]["requests"] if row["id"] == first["id"])
            first["outcome"] = copy["outcome"] = "unrecorded"
        base = {
            "domain": "agentcottage.h1.physical-cost-signature.v1", "plan_sha256": pin(plan),
            "roster_sha256": pin(roster), "broker_cell_sha256": pin(data),
        }
        roles = {
            "custodian": capture["assignments"], "launcher": capture["launches"],
            "meter": {"meter": capture["meter"], "allocation_pins": capture["allocation_pins"]},
        }
        capture["signatures"] = {
            role: fixture.KEYS[role].sign(encode({**base, "role": role, "item_sha256": pin(payload)})).hex()
            for role, payload in roles.items()
        }
        folder = output / name
        folder.mkdir()
        command = [str(binary), "score-h1-crossed-authenticated-costs-development"]
        document_pins = {}
        for label, value in zip(("plan", "oracle", "runs", "roster", "evidence"), (plan, oracle, data, roster, capture)):
            file = folder / f"{label}.json"
            file.write_bytes(encode(value))
            command.extend([str(file), pin(value)])
            document_pins[label] = pin(value)
        result = subprocess.run(command, check=False, capture_output=True, timeout=12)
        (folder / "stdout.json").write_bytes(result.stdout)
        (folder / "stderr.log").write_bytes(result.stderr)
        (folder / "exit.txt").write_text(f"{result.returncode}\n")
        assert result.returncode == 1 and not result.stderr, (name, result.returncode, result.stderr)
        report = json.loads(result.stdout)["report"]
        observed = report["cells"][0]
        assert len(report["cells"]) == 144
        candidate = observed["arms"]["candidate"]["charged"]
        broadcast = observed["arms"]["schedule_broadcast"]["charged"]
        assert (candidate, broadcast) == (19, 26)
        cap = 70 * broadcast // 100
        assert cap == 18 and candidate > cap
        assert observed["disposition"] == ("inconclusive" if missing else "failed")
        return {
            "input_sha256": document_pins, "scorer_exit": result.returncode,
            "combined_disposition": observed["disposition"], "reason": observed.get("reason"),
            "candidate_charge_lower_bound": candidate, "fixed_broadcast_charges": broadcast,
            "contact_cap_for_30_percent": cap, "budget_can_pass": False,
            "assigned_profiles": len(report["cells"]),
        }

    output.mkdir()
    return {"scope": "signed public fixture and conditional budget arithmetic",
            "recorded": run("recorded", False), "unrecorded": run("unrecorded", True)}


if __name__ == "__main__":
    binary, output, probe = (Path(arg).resolve() for arg in sys.argv[1:])
    print(json.dumps(verify(binary, output, probe), indent=2, sort_keys=True))

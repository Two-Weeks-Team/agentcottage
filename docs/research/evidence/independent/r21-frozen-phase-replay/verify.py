"""Verify signed phase receipts and replay captured R2.1 inputs without the adapter."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


FROZEN_BINARY = "9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83"
ADAPTER = "c5a959ecf2d45f0e7468644a724823a67c9937cf70f306263dadc6e92f4e2dbe"
CONTROLS = {
    "stale-registry": (97, ["directory", "registry", "routes"], 9),
    "matching-registry": (94, ["directory", "registry"], 10),
    "unrecorded-registry": (94, ["directory"], None),
}


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def canonical(data):
    return json.dumps(data, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def read(folder, name):
    raw = (folder / f"{name}.json").read_bytes()
    return json.loads(raw), sha(raw)


def verify_signed_source(folder):
    source, source_pin = read(folder, "source")
    scope, scope_pin = read(folder, "source-scope")
    observations, observations_pin = read(folder, "observations")
    _, plan_pin = read(folder, "plan")
    assert scope["plan_sha256"] == plan_pin
    binding = {
        "domain": "agentcottage.h1.source-capture-signature.v1",
        "role": "process_observer",
        "plan_sha256": plan_pin,
        "roster_sha256": scope_pin,
        "broker_cell_sha256": observations_pin,
        "item_sha256": sha(canonical(source["processes"])),
    }
    observer = Ed25519PublicKey.from_public_bytes(bytes.fromhex(scope["observer"]["public_key_hex"]))
    observer.verify(bytes.fromhex(source["signature"]), canonical(binding))
    return source, source_pin, observations, observations_pin


def replay_phase(binary, invocation):
    raw = invocation["input_json"].encode()
    with TemporaryDirectory(prefix="agentcottage-independent-r21.") as directory:
        (Path(directory) / "case.json").write_bytes(raw)
        child = subprocess.run([str(binary), "run", "case.json"], cwd=directory, env={},
                               capture_output=True, check=False, timeout=5)
    assert child.returncode == invocation["exit_code"] == 0
    assert child.stdout == invocation["stdout_json"].encode()
    assert child.stderr == invocation["stderr"].encode() == b""
    return {"phase": invocation["phase"], "input_sha256": sha(raw), "stdout_sha256": sha(child.stdout),
            "stderr_sha256": sha(child.stderr), "exit": child.returncode}


def control(binary, folder, condition):
    contacts, selective_phases, registry_tick = CONTROLS[condition]
    score, _ = read(folder, "stdout")
    cost, _ = read(folder, "cost")
    source, source_pin, observations, observations_pin = verify_signed_source(folder)
    assert score["source_observations_sha256"] == source_pin
    assert score["transport_observations_sha256"] == observations_pin
    assert score["coverage"]["confirmed_attempts"] == contacts
    assert score["source"]["checked_frozen_processes"] == 2
    assert score["source"]["accepted_processes"] == 48 and score["source"]["issues"] == []
    assert score["execution_safety"] == "unverified"
    assert not (folder / "stderr.log").read_bytes() and (folder / "exit.txt").read_text().strip() == "1"

    assigned = {item["run"]: item for item in cost["assignments"]}
    observed = [entry for item in observations["streams"] for entry in item["stream"]["entries"]]
    phases = []
    for process in source["processes"]:
        if process["interface"] != "frozen_r21":
            continue
        run = process["run"]
        record = process["frozen"]
        assignment = assigned[run]
        arm = assignment["arm"]
        route_ids = [route["id"] for route in json.loads(record["directory_json"])["routes"]]
        assert record["binary_sha256"] == FROZEN_BINARY and record["adapter_sha256"] == ADAPTER
        assert sha(record["directory_json"].encode()) == assignment["directory_sha256"]
        reads = process["reads"]
        seen = sorted((item for item in observed if item["run"] == run and item["phase"] == "during_episode"),
                      key=lambda item: item["disposition"]["dispatch_ordinal"])
        assert [sha(item["request_json"].encode()) for item in seen] == [item["request_sha256"] for item in reads]
        endpoints = [json.loads(item["request_json"])["endpoint"] for item in seen]
        assert all(item["disposition"]["state"] == "attempted" for item in seen)
        expected = selective_phases if arm == "frozen_r21" else ["directory", "routes"]
        assert [item["phase"] for item in record["invocations"]] == expected
        direct = [replay_phase(binary, item) for item in record["invocations"]]
        inputs = {item["phase"]: json.loads(item["input_json"])["rows"][0] for item in record["invocations"]}
        assert inputs["directory"]["coverage"] is None
        assert all(item["receipt"] is None for item in inputs["directory"]["routes"])
        if "registry" in inputs:
            normalized = json.loads(reads[0]["consumed_json"])
            claim = inputs["registry"]["coverage"]
            assert claim == normalized["registry_coverage"] and claim["tick"] == registry_tick
        if "routes" in inputs:
            replies = {endpoint: json.loads(read["consumed_json"])["route_reply"].get("receipt")
                       for endpoint, read in zip(endpoints, reads, strict=True) if endpoint != "registry"}
            assert replies == {item["id"]: item["receipt"] for item in inputs["routes"]["routes"]}

        if condition == "unrecorded-registry" and arm == "frozen_r21":
            assert endpoints == ["registry"] and reads[0]["consumed_json"] is None
            assert seen[0]["disposition"]["outcome"] == "unrecorded"
            assert process["terminal_json"] is None
            cell = score["report"]["cells"][0]
            assert cell["compared"] == [] and cell["disposition"] == "inconclusive"
            assert cell["arms"][arm]["source_unresolved_ids"] == [assignment["root"]]
            terminal_source = None
        else:
            expected_endpoints = route_ids
            if arm == "frozen_r21":
                expected_endpoints = ["registry"] + (route_ids if registry_tick == 9 else [])
            assert endpoints == expected_endpoints
            selected = "selective" if arm == "frozen_r21" else "schedule_broadcast"
            terminal = json.loads(process["terminal_json"])
            phase_output = json.loads(record["invocations"][-1]["stdout_json"])["rows"][0]["arms"][selected]
            assert terminal["attempts"] == endpoints and terminal["case_id"] == assignment["root"]
            terminal_source = terminal["source"]
            assert terminal_source == phase_output["source"] == {"disposition": "select", "day": 80}
            assert terminal["grant"] == phase_output["grant"] == "granted"
        phases.append({"run": run, "arm": arm, "addressed_endpoints": endpoints,
                       "raw_phase_replay": direct, "terminal_source": terminal_source})
    assert len(phases) == 2
    return {"confirmed_fixture_attempts": contacts, "source_observations_sha256": source_pin,
            "verified_process_observer_signature": True, "frozen_processes": phases}


def main():
    binary, source = map(Path, sys.argv[1:])
    binary = binary.resolve()
    assert sha(binary.read_bytes()) == FROZEN_BINARY
    results = {name: control(binary, source / name / "admitted", name) for name in CONTROLS}
    count = sum(len(process["raw_phase_replay"]) for item in results.values() for process in item["frozen_processes"])
    assert count == 12
    print(json.dumps({"scope": "public development fixture phase replay", "binary_sha256": FROZEN_BINARY,
                      "raw_phases_replayed": count, "controls": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

"""Record public R2.1 child invocations and count real fixture broker callbacks."""

import argparse
from copy import deepcopy
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


class ChildRecorder:
    TimeoutExpired = subprocess.TimeoutExpired

    def __init__(self):
        self.invocations = []

    def run(self, command, *, cwd, env, capture_output, timeout):
        raw = Path(cwd, "case.json").read_bytes()
        result = subprocess.run(command, cwd=cwd, env=env, capture_output=capture_output, timeout=timeout)
        self.invocations.append((raw, result))
        return result


def exercise(binary, projection, contract, variant, arm, folder):
    fixture = contract["controls"][variant]
    expected = contract["expectations"][variant][arm]
    directory = deepcopy(contract["directory"])
    directory["action"]["granted"] = fixture["action_granted"]
    routes = [item["id"] for item in directory["routes"]]
    claim = {
        "case_id": directory["id"], "tick": fixture["registry_tick"],
        "day": directory["local"]["day"], "revision": directory["local"]["revision"], "route_ids": routes,
    }
    callbacks = []
    recorder = ChildRecorder()
    projection.subprocess = recorder

    def dispatch(kind, endpoint):
        callbacks.append({"kind": kind, "endpoint": endpoint, "finished_children": len(recorder.invocations)})
        if kind == "registry":
            assert endpoint == "registry"
            return {"status": "delivered", "body": claim}
        assert kind == "schedule" and endpoint in routes
        return {"status": "delivered", "body": directory["local"]}

    result = projection.project(binary, directory, arm, dispatch)
    contacts = [row["endpoint"] for row in callbacks]
    assert contacts == expected["contacts"] == [row["endpoint"] for row in result["requests"]]
    assert result["error"] is None
    assert sorted(result["inquiry"]) == contract["inquiry_fields"]
    phases = result["phases"]
    assert [phase["phase"] for phase in phases] == expected["phases"]
    assert len(phases) == len(recorder.invocations)
    expected_grant = "granted" if fixture["action_granted"] else "refused"
    expected_source = {"disposition": "select", "day": 80} if fixture["action_granted"] else {"disposition": "not_evaluated"}
    assert result["inquiry"]["grant"] == expected_grant and result["inquiry"]["source"] == expected_source
    if callbacks:
        assert callbacks[0]["finished_children"] == 1

    folder.mkdir()
    (folder / "projection.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    invocations = []
    for phase, (raw, child) in zip(phases, recorder.invocations, strict=True):
        name = phase["phase"]
        assert child.returncode == phase["exit"] == 0 and not child.stderr
        assert digest(raw) == phase["input_sha256"]
        case, = json.loads(raw)["rows"]
        assert case == phase["input"]
        outputs, = json.loads(child.stdout)["rows"]
        assert outputs["id"] == directory["id"]
        arms = outputs["arms"]
        assert sorted(arms) == contract["legacy_stdout_arms"]
        inquiry = {field: arms[arm][field] for field in contract["inquiry_fields"]}
        assert inquiry == phase["inquiry"]
        if name == "directory":
            assert case["coverage"] is None and all(route["receipt"] is None for route in case["routes"])
        (folder / f"{name}.input.json").write_bytes(raw)
        (folder / f"{name}.stdout.json").write_bytes(child.stdout)
        (folder / f"{name}.stderr.log").write_bytes(child.stderr)
        invocations.append({
            "phase": name,
            "exit": child.returncode,
            "input_sha256": digest(raw),
            "stdout_sha256": digest(child.stdout),
            "modeled_arms": len(arms),
            "modeled_writes": sum(trace["written"] is not None for trace in arms.values()),
        })
    assert invocations[0]["modeled_writes"] == expected["model_writes_before_first_contact"]
    return {
        "variant": variant, "arm": arm, "addressed_contacts": len(callbacks), "callbacks": callbacks,
        "child_invocations": invocations, "source": result["inquiry"]["source"], "grant": result["inquiry"]["grant"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("projection", type=Path)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    raw_contract = Path(__file__).with_name("contract.json").read_bytes()
    contract = json.loads(raw_contract)
    if digest(args.binary.read_bytes()) != contract["frozen_binary"]["sha256"]:
        raise ValueError("frozen executable SHA-256 mismatch")
    if digest(args.projection.read_bytes()) != contract["projection"]["sha256"]:
        raise ValueError("frozen projection SHA-256 mismatch")
    spec = importlib.util.spec_from_file_location("frozen_projection", args.projection)
    projection = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(projection)

    args.directory.mkdir()
    runs = []
    for variant, arms in contract["expectations"].items():
        for arm in arms:
            folder = args.directory / f"{variant}-{arm}"
            runs.append(exercise(args.binary, projection, contract, variant, arm, folder))
    payload = {"scope": contract["scope"], "contract_sha256": digest(raw_contract), "runs": runs}
    (args.directory / "summary.json").write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()

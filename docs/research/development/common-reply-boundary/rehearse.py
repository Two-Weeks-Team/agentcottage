"""Project common response admission into the pinned stream and frozen R2.1."""

import copy
import hashlib
import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

BRIDGE_PIN = "c5a959ecf2d45f0e7468644a724823a67c9937cf70f306263dadc6e92f4e2dbe"
FROZEN_PIN = "9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83"
SCHEMA = "agentcottage.broker-response-development.v1"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def origin(endpoint):
    return f"independently-pinned-fixture-origin-{endpoint}"


def admit(binary, meter, scope_pin, sequence, channel, endpoint, reply):
    assert sequence == len(meter) + 1
    event = {"sequence": sequence, "channel": channel, "endpoint": endpoint, "charged": 1}
    meter.append(event)
    envelope = {"schema": SCHEMA, "scope_sha256": scope_pin, "sequence": sequence,
                "endpoint": endpoint, "reply": reply}
    payload = (json.dumps(envelope, sort_keys=True) + "\n").encode("utf-8")
    process = subprocess.run(
        [str(binary), "validate-broker-response-development", str(sequence), channel,
         endpoint, origin(endpoint), scope_pin],
        input=payload, capture_output=True, timeout=5, check=False,
    )
    event.update(reply_sha256=sha(payload), decoder_exit=process.returncode)
    if process.returncode != 0:
        assert process.returncode == 2 and not process.stdout
        event.update(outcome="invalid", diagnostic=process.stderr.decode().strip())
        return None
    assert not process.stderr
    admitted = json.loads(process.stdout)
    event["outcome"] = admitted["outcome"]
    return None if admitted["stop"] else admitted


def frozen_run(decoder, binary, bridge, case, scope_pin, arm, replies, registry=None):
    meter = []
    directory = copy.deepcopy(case)
    for field in ("coverage", "observer_fault", "false_claim_day"):
        del directory[field]
    for route in directory["routes"]:
        del route["receipt"]

    def dispatch(kind, endpoint):
        channel = "registry" if kind == "registry" else "route"
        payload = registry if channel == "registry" else replies.get(endpoint)
        if payload is None:
            payload = {"status": "unrecorded"}
        admitted = admit(decoder, meter, scope_pin, len(meter) + 1, channel, endpoint, payload)
        if admitted is None:
            return {"status": "invalid"}
        if admitted["outcome"] == "timeout":
            return {"status": "timeout"}
        if channel == "registry":
            return {"status": "delivered", "body": admitted["registry_coverage"]}
        return {"status": "delivered", "body": admitted["route_reply"]["receipt"]}

    result = bridge.project(binary, directory, arm, dispatch)
    assert [item["endpoint"] for item in meter] == [item["endpoint"] for item in result["requests"]]
    return {"meter": meter, "legacy": result, "source": (result["inquiry"] or {}).get("source")}


def modern_run(decoder, broker, root, sandbox, case, trust, replies, arm="schedule_broadcast"):
    public = broker.startup(case, trust, arm)["directory"]
    directory_json = json.dumps(public, sort_keys=True, separators=(",", ":"))
    scope_pin = sha(directory_json.encode("utf-8"))
    command = [
        *sandbox, "run-resilient-pinned-stream-development", arm,
        scope_pin, sha(trust),
    ]
    wire = {
        "schema": "agentcottage.h1.pinned-stream-development.v1",
        "directory_json": directory_json, "trust_json": trust.decode("utf-8"),
    }
    path = root / "broker-private" / "replies.json"
    path.write_text(json.dumps(replies, sort_keys=True), encoding="utf-8")
    meter = []

    def gate(sequence, endpoint, reply):
        admitted = admit(decoder, meter, scope_pin, sequence, "route", endpoint, reply)
        return admitted["route_reply"] if admitted is not None else None

    result = broker.transact(command, root / "candidate", {"arm": arm, "directory": public},
                             path, wire_start=wire, response_gate=gate)
    assert [item["endpoint"] for item in meter] == [item["route"] for item in result["contacts"]]
    return {"meter": meter, "modern": result, "source": (result["finished"] or {}).get("source")}


def run_controls(decoder, binary, bridge, broker, root, sandbox, template, trust):
    fixture = template["case"]
    case = copy.deepcopy(fixture)
    case["routes"][2]["receipt"].update(revision=2, day=81)
    public = broker.startup(case, trust, "schedule_broadcast")["directory"]
    scope_pin = sha(json.dumps(public, sort_keys=True, separators=(",", ":")).encode("utf-8"))
    replies = {route["id"]: {
        "status": "delivered_route", "origin_ref": origin(route["id"]),
        "receipt": route["receipt"], "attachments": [],
    } for route in case["routes"]}
    first = case["routes"][0]["id"]
    malformed = copy.deepcopy(replies[first])
    malformed["receipt"]["day"] = 367
    foreign = dict(replies[first], origin_ref="wrong-fixture-origin")

    ordinary = {}
    for name, replacement in (
        ("complete", replies[first]),
        ("malformed", malformed),
        ("wrong_origin", foreign),
        ("unrecorded", None),
        ("empty", {"status": "empty", "origin_ref": origin(first)}),
        ("timeout", {"status": "timeout"}),
    ):
        assigned = copy.deepcopy(replies)
        if replacement is None:
            del assigned[first]
        else:
            assigned[first] = replacement
        modern = modern_run(decoder, broker, root, sandbox, case, trust, assigned)
        frozen = frozen_run(decoder, binary, bridge, case, scope_pin, "schedule_broadcast", assigned)
        assert modern["meter"] == frozen["meter"], name
        ordinary[name] = {"current": modern, "frozen": frozen}

    for name, outcome in (("malformed", "invalid"), ("wrong_origin", "invalid"), ("unrecorded", "unrecorded")):
        current, frozen = ordinary[name]["current"], ordinary[name]["frozen"]
        assert len(current["meter"]) == 1 and current["meter"][0]["outcome"] == outcome
        assert current["source"] is None and frozen["source"] is None
        assert current["modern"]["exit"] == 2 and frozen["legacy"]["error"] == "invalid broker reply"
    for name in ("complete", "empty", "timeout"):
        current, frozen = ordinary[name]["current"], ordinary[name]["frozen"]
        assert len(current["meter"]) == 4 and current["modern"]["exit"] == 0
        assert current["meter"][0]["outcome"] == ("delivered" if name == "complete" else name)
        assert frozen["source"] == {"disposition": "select", "day": 81}
        assert current["source"] == ({"disposition": "abstain_missing"} if name == "timeout"
                                     else {"disposition": "select", "day": 81})

    coverage = {"case_id": case["id"], "tick": case["tick"], "revision": case["local"]["revision"],
                "day": case["local"]["day"], "route_ids": [route["id"] for route in case["routes"]]}
    registry = {}
    for name, issuer, claim in (
        ("literal", origin("registry"), coverage),
        ("wrong_tick", origin("registry"), dict(coverage, tick=coverage["tick"] - 1)),
        ("wrong_origin", "another-fixture-origin", coverage),
        ("missing_revision", origin("registry"), {k: v for k, v in coverage.items() if k != "revision"}),
    ):
        result = frozen_run(decoder, binary, bridge, case, scope_pin, "selective", replies, {
            "status": "delivered_registry", "origin_ref": issuer, "claim_json": json.dumps(claim),
        })
        expected = {"wrong_origin": "origin_rejected", "missing_revision": "unrepresentable"}.get(name, "delivered")
        assert result["meter"][0]["outcome"] == expected
        assert result["source"] == {"disposition": "select", "day": 80 if name == "literal" else 81}
        assert len(result["meter"]) == (1 if name == "literal" else 5)
        projected = result["legacy"]["phases"][1]["input"]["coverage"]
        assert projected == (claim if expected == "delivered" else None)
        registry[name] = result
    for name, issuer, outcome in (
        ("explicit_empty", origin("registry"), "empty"),
        ("empty_wrong_origin", "another-fixture-origin", "origin_rejected"),
    ):
        result = frozen_run(decoder, binary, bridge, case, scope_pin, "selective", replies, {
            "status": "empty", "origin_ref": issuer,
        })
        assert len(result["meter"]) == 5 and result["meter"][0]["outcome"] == outcome
        assert result["legacy"]["phases"][1]["input"]["coverage"] is None
        assert result["source"] == {"disposition": "select", "day": 81}
        assert result["legacy"]["error"] is None
        registry[name] = result
    carrier_replies = {route["id"]: {
        "status": "delivered_route", "origin_ref": origin(route["id"]),
        "receipt": route["receipt"], "attachments": [],
    } for route in fixture["routes"]}
    relay, attachments = next(iter(template["relays"].items()))
    carrier_replies[relay] = {"status": "empty", "origin_ref": origin(relay), "attachments": attachments}
    carried = modern_run(decoder, broker, root, sandbox, fixture, trust, carrier_replies, arm="candidate")
    final = carried["modern"]["finished"]
    assert carried["source"] == {"disposition": "select", "day": 80}
    assert len(carried["meter"]) == 2 and carried["meter"][-1]["outcome"] == "empty"
    assert final["relied_on_proof"] and len(final["checks"]) == 2
    assert all(check["verified"] for check in final["checks"])
    return {"case_directory_sha256": scope_pin, "ordinary": ordinary, "registry": registry,
            "empty_with_carried_proof": carried}


def main():
    binary, frozen, bridge_source = (Path(arg).resolve() for arg in sys.argv[1:])
    assert sha(frozen.read_bytes()) == FROZEN_PIN
    assert sha(bridge_source.read_bytes()) == BRIDGE_PIN
    bridge = load("frozen_r21_recipe", bridge_source)
    broker = load("current_broker_fixture", Path("docs/research/development/h1-stream/broker-fixture.py"))
    fixture = json.loads((broker.SIGNED / "signed.fixture.json").read_bytes())["rows"][0]
    trust = (broker.SIGNED / "trust.fixture.json").read_bytes()
    with tempfile.TemporaryDirectory(prefix="agentcottage-common-reply.") as tmp:
        root = Path(tmp).resolve()
        (root / "candidate").mkdir()
        (root / "broker-private").mkdir()
        local_binary = root / "runner"
        shutil.copy2(binary, local_binary)
        sandbox = broker.child_sandbox(root, local_binary)[:-1]
        evidence = run_controls(binary, frozen, bridge, broker, root, sandbox, fixture, trust)
    print(json.dumps({"scope": "development_common_response_boundary", **evidence},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

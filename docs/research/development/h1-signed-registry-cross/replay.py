"""Replay observed frozen routes under the fixed direct registry availability conditions."""

from collections import defaultdict
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tarfile


HERE = Path(__file__).resolve().parent


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


previous = load("complete_registry", HERE.parent / "h1-frozen-selective-crossed/replay.py")
crossed, baseline = previous.crossed, previous.baseline


def sign_reply(binary, fixture, folder, launch, reply, broker_file, observer):
    folder.mkdir()
    raw = launch["request_json"].encode()
    request = json.loads(raw)
    frame = {name: request[name] for name in ("endpoint", "scope_sha256", "sequence")}
    frame.update(schema="agentcottage.broker-response-development.v1", reply=reply)
    encoded = fixture.encode(frame) + b"\n"
    pin = crossed.digest(raw)
    broker_pin = crossed.digest(broker_file.read_bytes())
    statement = json.dumps({"domain": "agentcottage.broker-reply-signature.v1", "request_sha256": pin,
                            "roster_sha256": broker_pin, "reply_sha256": crossed.digest(encoded)},
                           separators=(",", ":")).encode()
    signer = fixture.fixtures.source.key(reply.get("origin_ref", observer))
    envelope = fixture.encode({"schema": "agentcottage.signed-broker-reply-development.v1",
                               "frame_json": encoded.decode(), "signature_hex": signer.sign(statement).hex()}) + b"\n"
    path = folder / "request.json"
    path.write_bytes(raw)
    command = "validate-signed-broker-response-development"
    result = subprocess.run([str(binary), command, str(path), pin, str(broker_file), broker_pin],
                            input=envelope, capture_output=True, timeout=5, check=False)
    for name, value in (("stdin.json", envelope), ("stdout.json", result.stdout), ("stderr.log", result.stderr)):
        (folder / name).write_bytes(value)
    argv = ["$BINARY", command, "request.json", pin, "../../broker.json", broker_pin]
    (folder / "invocation.json").write_bytes(fixture.encode({"argv": argv, "exit": result.returncode}) + b"\n")
    assert result.returncode == 0 and not result.stderr, result.stderr
    return {"request_sha256": pin, "envelope_json": envelope.decode(), "consumed_json": result.stdout.decode(),
            "child_input_json": None}


def observe(fixture, binary, frozen, bridge, assignment, process, schedule, registry, broker_file, folder):
    folder.mkdir()
    run = assignment["run"]
    directory = process["frozen"]["directory_json"]
    assert process["startup_sha256"] == schedule["startup_sha256"] == crossed.digest(directory.encode())
    offered = {}
    for item in schedule["reads"]:
        frame = json.loads(json.loads(item["envelope_json"])["frame_json"])
        assert frame["scope_sha256"] == process["startup_sha256"]
        offered[frame["endpoint"]] = frame["reply"]
    observer = json.loads(broker_file.read_bytes())["observer"]["actor_ref"]
    calls, reads = [], []

    def offer(kind, endpoint):
        sequence = len(calls) + 1
        if sequence == 1:
            assert (kind, endpoint) == ("registry", "registry")
            reply = registry
        else:
            assert kind == "schedule" and endpoint in offered
            reply = offered[endpoint]
        launch = fixture.fixtures.additional(f"signed-registry-{assignment['root']}-{sequence}", assignment,
                                             endpoint, kind, "during_episode", "inquiry")
        request = {**json.loads(launch["request_json"]), "sequence": sequence}
        launch["request_json"] = fixture.encode(request).decode()
        received = sign_reply(binary, fixture, folder / str(sequence), launch, reply, broker_file, observer)
        reads.append(received)
        normalized = json.loads(received["consumed_json"])
        assert not normalized["stop"]
        outcome = normalized["outcome"]
        assert outcome == ("timeout" if reply["status"] == "timeout" else "delivered")
        calls.append((launch, fixture.fixtures.event_for(launch, assignment, outcome=outcome)))
        if outcome == "timeout":
            assert kind == "registry" and normalized["registry_coverage"] is None
            return {"status": "timeout"}
        content = (normalized["registry_coverage"] if kind == "registry"
                   else normalized["route_reply"]["receipt"])
        return {"status": "delivered", "body": content}

    child = fixture.fixtures.frozen_fixture.Capture(frozen)
    bridge.subprocess = child
    observed = bridge.project(frozen, json.loads(directory), "selective", offer)
    (folder / "dispatches.json").write_bytes(fixture.encode(observed) + b"\n")
    assert observed["error"] is None, run
    endpoints = [json.loads(launch["request_json"])["endpoint"] for launch, _ in calls]
    assert endpoints == [request["endpoint"] for request in observed["requests"]]
    assert [meter["event"]["outcome"] for _, meter in calls] == [row["outcome"] for row in observed["requests"]]
    phases = child.invocations
    for phase, invocation in zip(observed["phases"], phases, strict=True):
        invocation["phase"] = phase["phase"]
        assert phase["input_sha256"] == crossed.digest(invocation["input_json"].encode())
        assert invocation["exit_code"] == 0 and not invocation["stderr"]
    assert [item["phase"] for item in phases] == ["directory", "registry"] + (["routes"] if len(calls) > 1 else [])
    terminal = json.loads(process["terminal_json"])
    assert {name: terminal[name] for name in ("source", "grant")} == {
        name: observed["inquiry"][name] for name in ("source", "grant")}
    terminal["attempts"] = endpoints
    process.update(reads=reads, terminal_json=(fixture.encode(terminal) + b"\n").decode())
    process["frozen"]["invocations"] = phases
    (folder / "frozen-transcript.json").write_bytes(fixture.encode(process["frozen"]) + b"\n")
    return calls


def reaccount(fixture, common, replacements, assigned):
    cost = common["cost"]
    cell, = common["runs"]["cells"]
    allocated = {item["request_id"]: item for item in cell["allocation"]["rows"]}
    previous_meter = {item["event"]["id"]: item for item in cost["meter"]}
    combined = []
    saved_runs = set()
    for launch in cost["launches"]:
        run = launch["run"]
        if run in replacements:
            assert launch["phase"] == "during_episode"
            if run not in saved_runs:
                combined.extend(replacements[run])
                saved_runs.add(run)
        else:
            combined.append((launch, previous_meter[launch["id"]]))
    assert saved_runs == set(replacements)
    cost["launches"] = [launch for launch, _ in combined]
    cost["meter"] = [meter for _, meter in combined]
    cell["meter"]["requests"] = [meter["event"] for _, meter in combined]
    cell["allocation"]["rows"] = [allocated.get(launch["id"], {"request_id": launch["id"],
                                  "beneficiaries": ["frozen_r21"]}) for launch, _ in combined]
    cost["allocation_pins"] = [{"key": cell["key"], "sha256": fixture.pin(cell["allocation"])}]
    streams = defaultdict(list)
    for timestamp, (launch, meter) in enumerate(combined, 1001):
        run = launch["run"]
        assert meter["run"] == run and meter["event"]["payer"] == assigned[run]["arm"]
        request = json.loads(launch["request_json"])
        stream = streams[request["channel"]]
        stream.append({"index": len(stream) + 1, "observed_ms": timestamp, "run": run, "phase": launch["phase"],
                       "request_json": launch["request_json"], "disposition": {"state": "attempted",
                       "dispatch_ordinal": request["sequence"], "outcome": meter["event"]["outcome"]}})
    common["source-scope"]["assignments_sha256"] = fixture.pin(cost["assignments"])
    for signed in common["observations"]["streams"]:
        stream = signed["stream"]
        rows = streams[stream["channel"]]
        stream.update(entries=rows, entries_sha256=fixture.pin(rows), closing_index=len(rows))
        signed["signature"] = fixture.fixtures.sign(
            fixture.fixtures.transport.OBS_KEY, "transport_observer", stream,
            "agentcottage.h1.transport-coverage-signature.v2", fixture.pin(common["plan"]),
            fixture.pin(common["scope"]), fixture.pin(common["roster"]))
    fixture.fixtures.sign_cost(common)
    fixture.fixtures.sign_process(common)


def build(fixture, binary, frozen, bridge, original, canonical_replies, registry, offer_roots, folder):
    folder.mkdir()
    broker_file = folder / "broker.json"
    broker_file.write_bytes(original["broker.json"])
    complete = "relay-0001-erased-1-complete"
    profile = f"relay-0001-erased-1-{registry}"
    common = {name: json.loads(original[f"{name}.json"].replace(complete.encode(), profile.encode()))
              for name in fixture.composed.COMMON}
    cell, = common["runs"]["cells"]
    cell["key"]["registry"] = registry
    assigned = {row["run"]: row for row in common["cost"]["assignments"]}
    for value in assigned.values():
        value["key"] = cell["key"]
    by_run = {row["run"]: row for row in common["source"]["processes"]}
    by_root = {(row["root"], row["arm"]): by_run[row["run"]] for row in assigned.values()}
    selective = {row["root"]: row for row in cell["policy"]["rows"] if row["arm"] == "frozen_r21"}
    replacements = {}
    for root, frame in sorted(canonical_replies.items()):
        process = by_root[root, "frozen_r21"]
        run = process["run"]
        reply = frame["reply"] if root in offer_roots else {"status": "timeout"}
        calls = observe(fixture, binary, frozen, bridge, assigned[run], process, by_root[root, "schedule_broadcast"],
                        reply, broker_file, folder / root)
        replacements[run] = calls
        selective[root]["attempts"] = [{"id": launch["id"], "endpoint": meter["event"]["endpoint"],
                                       "kind": launch["kind"]} for launch, meter in calls]
    reaccount(fixture, common, replacements, assigned)
    raw = {name: fixture.encode(value) for name, value in common.items()}
    effects_dir = folder / "effects"
    effects_dir.mkdir()
    plan, effects, runtime, _ = fixture.fixture.fixture(common, effects_dir)
    joint_plan = json.loads(original["joint-plan.json"])
    joint_plan["conditioned"] = fixture.composed.joined_plan(raw, fixture.prior.planned_joint(common),
                                                            crossed.digest(original["inventory.json"]))
    assert joint_plan["conditioned"]["joint"] == plan
    assert fixture.composed.runtime_pins(raw) == runtime
    body = joint_plan["carrier"]["condition"]
    body["key"] = cell["key"]
    latest = {**original, **{f"{name}.json": value for name, value in raw.items()}}
    joint_plan["carrier"]["signature"] = crossed.custody(fixture, latest, body)
    crossed.JOINT_DOMAIN = "agentcottage.h1h2.crossed-frozen-schedule-capture-signature.v1"
    signed = crossed.effect_seal(fixture, joint_plan, effects, runtime)
    return {**latest, **{f"{name}.json": value for name, value in signed.items()}}


def verify(result, fixture, expected, oracle, original, registry, mismatches):
    code, stdout, stderr = result
    assert code == 1 and stdout and not stderr, (code, stderr)
    value = json.loads(stdout)
    assert value["report"]["primary_disposition"] == "inconclusive"
    assert not value["coverage"]["issues"] and not value["source"]["issues"], value["source"]["issues"]
    assert value["coverage"]["confirmed_attempts"] == value["coverage"]["matched_attempts"] == expected["physical"]
    assert value["source"]["checked_frozen_processes"] == 24 and value["source"]["accepted_processes"] == 48
    cell = fixture.composed.completed_cell(value)
    assert cell["key"] == {"mask": oracle["relay_loss_mask"], "erased_witness": oracle["erased_witness"],
                           "registry": registry}
    arms = cell["arms"]
    assert all(row["exact"] == oracle["each_arm_exact"] and row["incorrect_grants"] == oracle["each_arm_grant_errors"]
               for row in arms.values())
    charges = {name: row["charged"] for name, row in arms.items()}
    assert charges == {"candidate": oracle["candidate_charged"], "schedule_broadcast": oracle["schedule_units"],
                       "frozen_r21": expected["frozen_routes"] + expected["frozen_registry"],
                       "independent_comparator": oracle["modeled_fourth_charged"]}
    assert len(cell["compared"]) == expected["comparisons"]
    assert cell["disposition"] == ("inconclusive" if mismatches else "passed")
    condition, = value["condition"]["profiles"]
    assert condition["key"] == cell["key"] and condition["observed_registry_attempts"] == expected["frozen_registry"]
    assert not condition["uncontacted_roots"]
    assert {issue["run"].rsplit(".", 1)[1] for issue in condition["issues"]} == mismatches
    assert len(condition["issues"]) == len(mismatches)
    assert all(issue["kind"] == "registry_reply_mismatch" for issue in condition["issues"])
    old_run = f"relay-0001-erased-1-{registry}"
    normalized_joint = json.loads(fixture.encode(value["joint"]).replace(old_run.encode(), b"relay-0001-erased-1-complete"))
    baseline_joint = original["joint"]
    # The new signed profile is a separate admission and may localize gate status
    # at the new condition, but effect observation and its assignment stay distinct.
    assert normalized_joint["assigned"] == baseline_joint["assigned"] == oracle["h2_assignments"]
    audit = normalized_joint["effect_audit"]
    assert audit["audit_unresolved"] == oracle["h2_unresolved"]
    wrong_day, = [row for row in audit["rows"] if row.get("wrong_day_attributed_independently")]
    assert wrong_day["attribution"]["independently_attributed_effect"]["day"] == oracle["independently_attributed_day"]
    assert wrong_day["independent"]["confirmation"] is None
    assert audit == baseline_joint["effect_audit"]
    return {"exit": code, "physical": expected["physical"], "charges": charges, "comparisons": len(cell["compared"]),
            "cap_passes": charges["candidate"] <= oracle["cap"], "registry_issues": condition["issues"],
            "h2_assigned": audit["assigned"], "h2_unresolved": audit["audit_unresolved"],
            "stdout_sha256": crossed.digest(stdout)}


def main():
    binary, frozen, adapter, archive_path, claim_file, output = (Path(arg).resolve() for arg in sys.argv[1:])
    oracle = json.loads((HERE / "oracle.json").read_bytes())
    for path, pin in ((binary, previous.BINARY), (frozen, baseline.FROZEN_BINARY), (adapter, baseline.ADAPTER),
                      (archive_path, oracle["archived_complete_sha256"])):
        assert crossed.digest(path.read_bytes()) == pin, path
    with tarfile.open(archive_path, "r:gz") as archive:
        command, original, receipt = crossed.load_invocation(archive, "canonical")
    fixture = crossed.load_fixture()
    bridge = load("frozen_registry_projection", adapter)
    canonical = previous.canonical_replies(claim_file, original["inventory.json"])
    complete = json.loads(receipt[1])
    plan = json.loads(original["plan.json"])
    assert plan["intermittent_roots"] == oracle["intermittent_claim_roots"]
    assert [row["routes"] for row in plan["closure"]] == oracle["closure_route_counts"]
    assert all(item["unavailable"] == "timeout" for item in json.loads(original["inventory.json"])["inventory"]["roots"])
    intermittent = set(plan["intermittent_roots"])
    output.mkdir()
    profiles = oracle["profiles"]
    replay = crossed.invoke(binary, output, "complete", command, original)
    assert replay == receipt
    summary = {"scope": oracle["scope"], "empirical_primary_credit": oracle["primary_empirical_credit"],
               "profiles": {"complete": verify(replay, fixture, profiles["complete"], oracle, complete,
                                               "complete", set())}}
    unavailable_inputs = {}
    for label, registry, offered, mismatches in (("intermittent", "intermittent", intermittent, set()),
                                                ("unavailable", "unavailable", set(), set()),
                                                ("unavailable-as-intermittent", "intermittent", set(), intermittent)):
        inputs = build(fixture, binary, frozen, bridge, original, canonical, registry, offered, output / (label + "-runtime"))
        cost = json.loads(inputs["cost.json"])
        expected = profiles[label]
        selective_meter = [row["event"] for row in cost["meter"] if row["event"]["payer"] == "frozen_r21"]
        assert sum(row["kind"] == "schedule" for row in selective_meter) == expected["frozen_routes"]
        assert sum(row["kind"] == "registry" for row in selective_meter) == expected["frozen_registry"]
        assert sum(row["outcome"] == "timeout" for row in selective_meter) == expected["registry_timeouts"]
        if label == "unavailable":
            unavailable_inputs = inputs
        if mismatches:
            assert inputs.keys() == unavailable_inputs.keys()
            for name in ("inventory", "delivery-plan", "delivery-capture", "delivery-transport", "broker", "oracle", "plan"):
                assert inputs[f"{name}.json"] == unavailable_inputs[f"{name}.json"]
            assert [row["request_json"] for row in cost["launches"]] == [
                row["request_json"] for row in json.loads(unavailable_inputs["cost.json"])["launches"]]
            assert [row["reads"] for row in json.loads(inputs["source.json"])["processes"]] == [
                row["reads"] for row in json.loads(unavailable_inputs["source.json"])["processes"]]
        result = crossed.invoke(binary, output, label, command, inputs)
        summary["profiles"][label] = verify(result, fixture, expected, oracle, complete, registry, mismatches)
    payload = fixture.encode(summary) + b"\n"
    (output / "summary.json").write_bytes(payload)
    print(payload.decode(), end="")


if __name__ == "__main__":
    main()

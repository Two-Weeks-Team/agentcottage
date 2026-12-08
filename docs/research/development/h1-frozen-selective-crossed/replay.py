"""Run an exact signed frozen selective control with newly offered synthetic claims."""

from collections import defaultdict
from copy import deepcopy
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tarfile


HERE = Path(__file__).resolve().parent
ARCHIVE = "0773d95117cb7a18ada9239b3e461543e432e8bad5fe301bd180765f2dfbaf1d"
CLAIMS = "4f9837561619b9855dc8db3aac0b5dbf9f577225a163697f97e6aecfe69dd9a6"
BINARY = "003baa82c0cc5c99f714d095dc4472974a93e28f717641a88fa0e6327cae03df"
CHANGED = ("public-closure-1", "public-closure-2", "public-closure-3")


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


helpers = load("frozen_schedule_probe", HERE.parent / "h1-crossed-frozen-schedule/probe.py")
crossed, baseline = helpers.crossed, helpers.baseline


def canonical_replies(path, inventory):
    assert crossed.digest(path.read_bytes()) == CLAIMS
    committed = {row["root"]: row for row in json.loads(inventory)["inventory"]["roots"]}
    frames = {}
    for line in path.read_bytes().splitlines():
        record = json.loads(line)
        if record["label"].endswith("-canonical"):
            root = record["label"].removesuffix("-canonical")
            pin = committed[root]
            frame = json.loads(record["stdin"])
            assert record["exit"] == 0 and not record["stderr"]
            assert frame["scope_sha256"] == pin["directory_sha256"]
            assert crossed.digest(frame["reply"]["claim_json"].encode()) == pin["available_claim_sha256"]
            frames[root] = frame
    assert set(frames) == set(committed)
    return frames


def read_registry(binary, fixture, folder, launch, broker_file, frame):
    raw = launch["request_json"].encode()
    request = json.loads(raw)
    assert all(frame[key] == request[key] for key in ("sequence", "endpoint", "scope_sha256"))
    encoded = fixture.encode(frame) + b"\n"
    signature_payload = json.dumps({
        "domain": "agentcottage.broker-reply-signature.v1",
        "request_sha256": crossed.digest(raw),
        "roster_sha256": crossed.digest(broker_file.read_bytes()),
        "reply_sha256": crossed.digest(encoded),
    }, separators=(",", ":")).encode()
    endpoint_key = fixture.fixtures.source.key(frame["reply"]["origin_ref"])
    envelope = fixture.encode({"schema": "agentcottage.signed-broker-reply-development.v1",
                               "frame_json": encoded.decode(),
                               "signature_hex": endpoint_key.sign(signature_payload).hex()}) + b"\n"
    path = folder / "request.json"
    path.write_bytes(raw)
    argv = ["validate-signed-broker-response-development", str(path), crossed.digest(raw),
            str(broker_file), crossed.digest(broker_file.read_bytes())]
    received = subprocess.run([str(binary), *argv], input=envelope, capture_output=True, timeout=5, check=False)
    assert received.returncode == 0 and not received.stderr
    identity_free = ["$BINARY", argv[0], "request.json", argv[2], "../broker.json", argv[4]]
    (folder / "invocation.json").write_bytes(fixture.encode({"argv": identity_free, "exit": received.returncode}) + b"\n")
    (folder / "stdin.json").write_bytes(envelope)
    (folder / "stdout.json").write_bytes(received.stdout)
    (folder / "stderr.log").write_bytes(received.stderr)
    return {"request_sha256": crossed.digest(raw), "envelope_json": envelope.decode(),
            "consumed_json": received.stdout.decode(), "child_input_json": None}


def observe_replacement(fixture, binary, frozen, bridge, assignment, directory, process, frame, broker_file, folder):
    root = assignment["root"]
    folder.mkdir()
    assert crossed.digest(directory.encode()) == assignment["directory_sha256"] == process["startup_sha256"]
    new = fixture.fixtures.additional(f"complete-registry-replay-{root}", assignment, "registry",
                                      "registry", "during_episode", "inquiry")
    reads = []

    def offer(kind, endpoint):
        assert (kind, endpoint) == ("registry", "registry") and not reads
        read = read_registry(binary, fixture, folder, new, broker_file, frame)
        reads.append(read)
        normalized = json.loads(read["consumed_json"])
        assert normalized["outcome"] == "delivered" and not normalized["stop"]
        return {"status": "delivered", "body": normalized["registry_coverage"]}

    child = fixture.fixtures.frozen_fixture.Capture(frozen)
    bridge.subprocess = child
    observed = bridge.project(frozen, json.loads(directory), "selective", offer)
    assert observed["error"] is None
    (request,) = observed["requests"]
    assert request["endpoint"] == "registry" and len(reads) == 1
    phases = child.invocations
    for phase, invocation in zip(observed["phases"], phases, strict=True):
        invocation["phase"] = phase["phase"]
        assert phase["input_sha256"] == crossed.digest(invocation["input_json"].encode())
        assert invocation["exit_code"] == 0 and not invocation["stderr"]
    assert [phase["phase"] for phase in phases] == ["directory", "registry"]
    old_terminal = json.loads(process["terminal_json"])
    inquiry = observed["inquiry"]
    assert old_terminal["source"] == inquiry["source"] and old_terminal["grant"] == inquiry["grant"]
    terminal = {**old_terminal, "attempts": [request["endpoint"]]}
    process.update(interface="frozen_r21", reads=reads, terminal_json=(fixture.encode(terminal) + b"\n").decode(),
                   frozen={"directory_json": directory, "binary_sha256": baseline.FROZEN_BINARY,
                           "adapter_sha256": baseline.ADAPTER, "invocations": phases})
    (folder / "frozen-transcript.json").write_bytes(fixture.encode(process["frozen"]) + b"\n")
    return new


def reaccount(fixture, data, replacements):
    cost = data["cost"]
    cell, = data["runs"]["cells"]
    old_launch = {row["id"]: row for row in cost["launches"]}
    old_meter = {row["event"]["id"]: row for row in cost["meter"]}
    old_allocation = {row["request_id"]: row for row in cell["allocation"]["rows"]}
    retired = {ident for _, _, old in replacements for ident in old}
    start = {old[0]: (assignment, launch) for assignment, launch, old in replacements}
    streams = data["observations"]["streams"]
    observations = {row["request_json"]: row for signed in streams for row in signed["stream"]["entries"]}
    for ident, (assignment, launch) in start.items():
        original = old_launch[ident]
        attempt = observations[original["request_json"]]
        observations[launch["request_json"]] = {**attempt, "request_json": launch["request_json"]}
        new = launch["id"]
        old_meter[new] = fixture.fixtures.event_for(launch, assignment)
        old_allocation[new] = {"request_id": new, "beneficiaries": ["frozen_r21"]}
    cost["launches"] = [start[row["id"]][1] if row["id"] in start else row for row in cost["launches"]
                        if row["id"] not in retired or row["id"] in start]
    cost["meter"] = [old_meter[row["id"]] for row in cost["launches"]]
    cell["meter"]["requests"] = [entry["event"] for entry in cost["meter"]]
    cell["allocation"]["rows"] = [old_allocation[row["id"]] for row in cost["launches"]]
    cost["allocation_pins"][0]["sha256"] = fixture.pin(cell["allocation"])
    by_channel = defaultdict(list)
    for row, metered in zip(cost["launches"], cost["meter"], strict=True):
        by_channel[metered["channel"]].append(observations[row["request_json"]])
    for signed in streams:
        stream = signed["stream"]
        entries = sorted(by_channel[stream["channel"]], key=lambda row: row["observed_ms"])
        stream["entries"] = [{**row, "index": index} for index, row in enumerate(entries, 1)]
        stream["entries_sha256"] = fixture.pin(stream["entries"])
        stream["closing_index"] = len(entries)
        signed["signature"] = fixture.fixtures.sign(
            fixture.fixtures.transport.OBS_KEY, "transport_observer", stream,
            "agentcottage.h1.transport-coverage-signature.v2", fixture.pin(data["plan"]),
            fixture.pin(data["scope"]), fixture.pin(data["roster"]),
        )
    assert len(retired) == 11 and len(cost["launches"]) == len(cost["meter"]) == 86
    fixture.fixtures.sign_cost(data)
    fixture.fixtures.sign_process(data)


def complete(fixture, binary, legacy, bridge, original, frames, output):
    output.mkdir()
    broker_file = output / "broker.json"
    broker_file.write_bytes(original["broker.json"])
    common = {name: json.loads(original[f"{name}.json"]) for name in fixture.composed.COMMON}
    effects = json.loads(original["joint.json"])
    effects.pop("attestations")
    joint_plan = json.loads(original["joint-plan.json"])
    captures = {row["scope"]["run"]: row for row in effects["capture"]["rows"]}
    directories = {row["case_id"]: json.loads(row["candidate"]["startup"])["directory_json"]
                   for row in json.loads(original["delivery-capture.json"])["cases"]}
    processes = {row["run"]: row for row in common["source"]["processes"]}
    launches = defaultdict(list)
    for old in common["cost"]["launches"]:
        if old["phase"] == "during_episode":
            launches[old["run"]].append(old)
    selective = [row for row in common["cost"]["assignments"] if row["arm"] == "frozen_r21"]
    policy = {row["root"]: row for row in common["runs"]["cells"][0]["policy"]["rows"] if row["arm"] == "frozen_r21"}
    retained, replacements = [], []
    for row in selective:
        root, run = row["root"], row["run"]
        process = processes[run]
        if root not in CHANGED:
            recorder = fixture.fixtures.frozen_fixture.Capture(legacy)
            retained.append(baseline.replay_run(bridge, recorder, legacy, row, directories[root], launches[run], process))
            continue
        launch = observe_replacement(fixture, binary, legacy, bridge, row, directories[root], process,
                                     frames[root], broker_file, output / root)
        old = [value["id"] for value in policy[root]["attempts"]]
        assert old == [value["id"] for value in launches[run]]
        replacements.append((row, launch, old))
        policy[root]["attempts"] = [{"id": launch["id"], "endpoint": "registry", "kind": "registry"}]
        captures[run]["inquiry_terminal_json"] = process["terminal_json"]
    assert len(retained) == 9 and all(row["completed"] for row in retained)
    assert len(replacements) == 3
    retained_requests = [visit for row in retained for visit in row["matched_archived_attempts"]]
    assert sum(visit["channel"] == "route" for visit in retained_requests) == 12
    assert sum(visit["channel"] == "registry" for visit in retained_requests) == 1
    (output / "retained-frozen.json").write_bytes(fixture.encode(retained) + b"\n")
    reaccount(fixture, common, replacements)
    raw = {name: fixture.encode(value) for name, value in common.items()}
    crossed.JOINT_DOMAIN = "agentcottage.h1h2.crossed-frozen-schedule-capture-signature.v1"
    signed = crossed.effect_seal(fixture, joint_plan, effects, fixture.composed.runtime_pins(raw))
    changed = {**original, **{f"{name}.json": value for name, value in {**raw, **signed}.items()}}
    for name in ("inventory", "delivery-plan", "delivery-capture", "delivery-transport", "joint-plan", "broker"):
        assert changed[f"{name}.json"] == original[f"{name}.json"], name
    return changed


def verify(fixture, result, prior, delivered):
    code, stdout, stderr = result
    assert code == 1 and not stderr and stdout
    report = json.loads(stdout)
    assert report["scope"] == "synthetic_shared_frozen_schedule_delivery_and_effect_capture"
    assert report["coverage"]["confirmed_attempts"] == report["coverage"]["matched_attempts"] == 86
    assert not report["source"]["issues"] and report["source"]["checked_frozen_processes"] == 24
    assert report["source"]["accepted_processes"] == 48
    assert report["joint"] == prior["joint"] and report["joint"]["assigned"] == 48
    assert report["joint"]["effect_audit"]["audit_unresolved"] == 1
    assert report["report"]["primary_disposition"] == "inconclusive"
    cell = fixture.composed.completed_cell(report)
    assert {name: row["charged"] for name, row in cell["arms"].items()} == {
        "candidate": 18, "schedule_broadcast": 26, "frozen_r21": 16, "independent_comparator": 26}
    assert all(row["exact"] == 12 and row["incorrect_grants"] == 0 for row in cell["arms"].values())
    condition, = [row for row in report["condition"]["profiles"] if row["key"] == cell["key"]]
    assert condition["observed_registry_attempts"] == 4 and condition["uncontacted_roots"] == []
    issues = condition["issues"]
    if delivered:
        assert not issues and cell["disposition"] == "passed" and len(cell["compared"]) == 3
        selective, = [row for row in cell["compared"] if row["other"] == "frozen_r21"]
        assert selective["other_charged"] == 16 and selective["both_exact"] == 12
    else:
        assert cell["disposition"] == "inconclusive" and not cell["compared"]
        issue, = issues
        assert issue["kind"] == "registry_reply_mismatch" and issue["run"].endswith("frozen_r21.public-closure-2")
    return {"exit": code, "physical": 86, "h2_assigned": 48, "registry_attempts": 4,
            "comparisons": len(cell["compared"]), "disposition": cell["disposition"],
            "charges": {name: row["charged"] for name, row in cell["arms"].items()},
            "registry_issues": issues, "stdout_sha256": crossed.digest(stdout)}


def main():
    binary, frozen, projection, source, claim_file, output = (Path(arg).resolve() for arg in sys.argv[1:])
    for path, pin in ((binary, BINARY), (frozen, baseline.FROZEN_BINARY), (projection, baseline.ADAPTER), (source, ARCHIVE)):
        assert crossed.digest(path.read_bytes()) == pin, path
    with tarfile.open(source, "r:gz") as archive:
        command, original, original_receipt = crossed.load_invocation(archive, "admitted")
    fixture = crossed.load_fixture()
    projection = load("frozen_registry_projection", projection)
    canonical = canonical_replies(claim_file, original["inventory.json"])
    output.mkdir()
    assert crossed.invoke(binary, output, "historical", command, original) == original_receipt
    good = complete(fixture, binary, frozen, projection, original, canonical, output / "canonical-boundary")
    changed = deepcopy(canonical)
    changed["public-closure-2"]["reply"]["claim_json"] += " "
    failed = complete(fixture, binary, frozen, projection, original, changed, output / "whitespace-boundary")
    assert good["cost.json"] == failed["cost.json"] and good["observations.json"] == failed["observations.json"]
    for root in CHANGED:
        left = output / "canonical-boundary" / root
        right = output / "whitespace-boundary" / root
        for name in ("request.json", "stdout.json", "frozen-transcript.json"):
            assert (left / name).read_bytes() == (right / name).read_bytes(), (root, name)
        assert ((left / "stdin.json").read_bytes() != (right / "stdin.json").read_bytes()) == (root == "public-closure-2")
    prior = json.loads(original_receipt[1])
    summary = {"scope": "disclosed_synthetic_complete_registry_frozen_selective", "empirical_primary_credit": 0,
               "historical_physical_attempts": 94, "retired_routes_in_new_fixture": 11,
               "new_modeled_registry_attempts": 3, "historical_missing_reads_repaired": 0,
               "canonical": verify(fixture, crossed.invoke(binary, output, "canonical", command, good), prior, True),
               "whitespace": verify(fixture, crossed.invoke(binary, output, "whitespace", command, failed), prior, False)}
    raw = fixture.encode(summary) + b"\n"
    (output / "summary.json").write_bytes(raw)
    print(raw.decode(), end="")


if __name__ == "__main__":
    main()

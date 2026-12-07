"""Capture and verify exact inputs of the two unchanged frozen R2.1 arms."""

import copy
import importlib.util
import json
import subprocess
import sys
from pathlib import Path

ROOT = "public-closure-0"
FROZEN_PIN = "9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83"
BRIDGE_PIN = "c5a959ecf2d45f0e7468644a724823a67c9937cf70f306263dadc6e92f4e2dbe"
ARMS = {"frozen_r21": "selective", "schedule_broadcast": "schedule_broadcast"}
ROUTES = [f"closure-0-route-{index}" for index in range(3)]

spec = importlib.util.spec_from_file_location(
    "source_fixture", "docs/research/development/h1-source-admission/replay.py")
source = importlib.util.module_from_spec(spec)
spec.loader.exec_module(source)
encode, pin, sign, digest = source.encode, source.pin, source.sign, source.digest
transport = source.transport


def directory():
    return {
        "id": ROOT, "root": "public-frozen-phase-case", "target": "fixture-target",
        "stratum": "complete_closure", "tick": 10,
        "action": {"granted": True, "epoch": 4, "current_epoch": 4, "conflicting": False},
        "local_closure": True, "local": {"owner": "schedule", "revision": 1, "day": 80, "from": 1, "until": 20},
        "registry_granted": True,
        "routes": [{"id": route, "scope": "schedule", "granted": True, "reachable": True,
                    "relevant_advisory": False} for route in ROUTES],
    }


def adapt(inputs, public, condition):
    leaves_after_registry = condition != "stale-registry"
    stopped = condition == "unrecorded-registry"
    cost = inputs["cost"]
    cell, = inputs["runs"]["cells"]
    for label in inputs["oracle"]["rows"]:
        if label["root"] == ROOT:
            label["target"] = public["target"]
    inputs["roster"]["oracle_sha256"] = pin(inputs["oracle"])
    inputs["scope"]["cost_roster_sha256"] = pin(inputs["roster"])
    assignments = {row["run"]: row for row in cost["assignments"]}
    directory_pin = pin(public)
    for row in assignments.values():
        if row["root"] == ROOT:
            row["directory_sha256"] = directory_pin
    selective, = [row for row in assignments.values() if row["root"] == ROOT and row["arm"] == "frozen_r21"]
    scheduled = [launch for launch in cost["launches"] if launch["run"] == selective["run"]]
    row, = [row for row in cell["policy"]["rows"] if row["arm"] == "frozen_r21" and row["root"] == ROOT]
    position = cost["launches"].index(scheduled[0])
    if leaves_after_registry:
        ids = {launch["id"] for launch in scheduled}
        cost["launches"] = [launch for launch in cost["launches"] if launch["id"] not in ids]
        cost["meter"] = [item for item in cost["meter"] if item["event"]["id"] not in ids]
        cell["allocation"]["rows"] = [item for item in cell["allocation"]["rows"]
                                       if item["request_id"] not in ids]
        row["attempts"] = []
    ident = "fixture-frozen-registry-attempt"
    request = {"schema": "agentcottage.broker-request-development.v1",
               "scope_sha256": directory_pin, "sequence": 1, "channel": "registry",
               "endpoint": "registry", "nonce": "e7" * 32}
    cost["launches"].insert(position, {
        "id": ident, "run": selective["run"], "phase": "during_episode", "kind": "registry",
        "operation": "inquiry", "retry_of": None, "request_json": encode(request).decode(),
    })
    cost["meter"].append({
        "run": selective["run"], "channel": "registry", "units": 1,
        "nonce": request["nonce"], "request_sha256": pin(request),
        "event": {"id": ident, "kind": "registry", "endpoint": "registry", "payer": "frozen_r21",
                  "root": ROOT, "operation": "inquiry", "attempt": 1, "phase": "during_episode",
                  "outcome": "unrecorded" if stopped else "delivered", "authorization": "current"},
    })
    row["attempts"].insert(0, {"id": ident, "endpoint": "registry", "kind": "registry"})
    cell["allocation"]["rows"].append({"request_id": ident, "beneficiaries": ["frozen_r21"]})
    cost["allocation_pins"][0]["sha256"] = pin(cell["allocation"])

    meter = {item["event"]["id"]: item for item in cost["meter"]}
    streams = {channel: [] for channel in transport.CHANNELS}
    per_run = {}
    for index, launch in enumerate(cost["launches"], 1):
        same_phase = (launch["run"], launch["phase"])
        sequence = per_run.get(same_phase, 0) + 1
        per_run[same_phase] = sequence
        request = json.loads(launch["request_json"])
        request.update(scope_sha256=assignments[launch["run"]]["directory_sha256"], sequence=sequence)
        launch["request_json"] = encode(request).decode()
        item = meter[launch["id"]]
        item["request_sha256"] = pin(request)
        stream = streams[item["channel"]]
        stream.append({
            "index": len(stream) + 1, "observed_ms": 1000 + index, "run": launch["run"],
            "phase": launch["phase"], "request_json": launch["request_json"],
            "disposition": {"state": "attempted", "dispatch_ordinal": sequence,
                            "outcome": item["event"]["outcome"]},
        })
    cost["meter"] = [meter[launch["id"]] for launch in cost["launches"]]
    cell["meter"]["requests"] = [item["event"] for item in cost["meter"]]
    for signed in inputs["observations"]["streams"]:
        stream = signed["stream"]
        stream["entries"] = streams[stream["channel"]]
        stream["entries_sha256"] = pin(stream["entries"])
        stream["closing_index"] = len(stream["entries"])
        signed["signature"] = sign(transport.OBS_KEY, "transport_observer", stream,
                                   "agentcottage.h1.transport-coverage-signature.v2",
                                   pin(inputs["plan"]), pin(inputs["scope"]), pin(inputs["roster"]))
    if stopped:
        cell["outcomes"] = [item for item in cell["outcomes"]
                            if (item["root"], item["arm"]) != (ROOT, "frozen_r21")]


class Capture:
    def __init__(self, frozen):
        self.frozen = frozen
        self.invocations = []

    def run(self, argv, **options):
        assert argv == [str(self.frozen), "run", "case.json"]
        raw = (Path(options["cwd"]) / "case.json").read_bytes()
        child = subprocess.run(argv, **options)
        self.invocations.append({"input_json": raw.decode(), "stdout_json": child.stdout.decode(),
                                 "stderr": child.stderr.decode(), "exit_code": child.returncode})
        return child


def observed_process(bridge, frozen, public, assignment, record, launches):
    assert len(launches) == len(record["reads"])
    pending = iter(zip(launches, record["reads"]))

    def dispatch(kind, endpoint):
        launch, read = next(pending)
        request = json.loads(launch["request_json"])
        assert request["endpoint"] == endpoint and request["channel"] == ("registry" if kind == "registry" else "route")
        if read["consumed_json"] is None:
            return {"status": "invalid"}
        normalized = json.loads(read["consumed_json"])
        assert not normalized["stop"]
        if kind == "registry":
            return {"status": "delivered", "body": normalized["registry_coverage"]}
        return {"status": "delivered", "body": normalized["route_reply"]["receipt"]}

    capture = Capture(frozen)
    bridge.subprocess = capture
    legacy = bridge.project(frozen, public, ARMS[assignment["arm"]], dispatch)
    assert next(pending, None) is None
    stopped = record["terminal_json"] is None
    assert legacy["error"] == ("invalid broker reply" if stopped else None)
    phases = legacy["phases"]
    assert len(phases) == len(capture.invocations)
    for phase, invocation in zip(phases, capture.invocations):
        assert digest(invocation["input_json"].encode()) == phase["input_sha256"]
        if not public["target"].isascii():
            assert invocation["input_json"].isascii()
            assert json.dumps(public["target"], ensure_ascii=True) in invocation["input_json"]
        invocation["phase"] = phase["phase"]
    inquiry = legacy["inquiry"]
    assert (inquiry is None) == stopped
    terminal = None if stopped else encode({
        "type": "finished", "scope": "h1_streamed_development_inquiry_only",
        "case_id": ROOT, "source": inquiry["source"], "grant": inquiry["grant"],
        "attempts": [request["endpoint"] for request in legacy["requests"]],
    }).decode() + "\n"
    record.update(
        interface="frozen_r21",
        frozen={"directory_json": encode(public).decode(), "binary_sha256": FROZEN_PIN,
                "adapter_sha256": BRIDGE_PIN, "invocations": capture.invocations},
        terminal_json=terminal,
    )
    return {"arm": assignment["arm"], "requests": [call["endpoint"] for call in legacy["requests"]],
            "phases": [phase["phase"] for phase in phases],
            "serialized_source": None if stopped else inquiry["source"]}


def invoke(binary, dest, evidence, *, expect_rejected=None):
    dest.mkdir()
    argv = [str(binary), source.SCORE]
    for name, value in evidence.items():
        path = dest / f"{name}.json"
        path.write_bytes(encode(value))
        argv += [str(path), pin(value)]
    result = subprocess.run(argv, capture_output=True, timeout=25, check=False)
    (dest / "stdout.json").write_bytes(result.stdout)
    (dest / "stderr.log").write_bytes(result.stderr)
    (dest / "exit.txt").write_text(f"{result.returncode}\n")
    assert result.returncode == 1 and not result.stderr, (dest.name, result.returncode, result.stderr[:300])
    parsed = json.loads(result.stdout)
    if expect_rejected is None:
        assert parsed["source"]["checked_frozen_processes"] == 2
        assert parsed["source"]["accepted_processes"] == 48
        assert parsed["report"] is not None and parsed["execution_safety"] == "unverified"
    else:
        assert parsed["report"] is None
        assert [item["kind"] for item in parsed["source"]["issues"]] == [expect_rejected]
    return parsed["coverage"]["confirmed_attempts"]


def main():
    args = sys.argv[1:]
    unicode_target = args[-1] == "--unicode"
    if unicode_target:
        args.pop()
    binary, legacy, adapter, archive, dest = (Path(arg).resolve() for arg in args)
    assert digest(legacy.read_bytes()) == FROZEN_PIN and digest(adapter.read_bytes()) == BRIDGE_PIN
    spec = importlib.util.spec_from_file_location("frozen_r21_projection", adapter)
    bridge = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(bridge)
    dest.mkdir()
    public = directory()
    if unicode_target:
        public["target"] = "서울 🧪"
    summary = {}
    for name in ("stale-registry", "matching-registry", "unrecorded-registry"):
        stops = name == "unrecorded-registry"
        falls_back = name == "stale-registry"
        folder = dest / name
        folder.mkdir()
        claim = {"case_id": ROOT, "tick": 9 if falls_back else 10,
                 "revision": 1, "day": 80, "route_ids": ROUTES}
        inputs, source_records, resign_cost, seal, _ = source.fixture(
            binary, folder, archive, adapt=lambda bundle: adapt(bundle, public, name),
            registry_claim=claim,
        )
        resign_cost(inputs)
        records = source_records(inputs)
        observed = []
        for assignment in inputs["cost"]["assignments"]:
            if assignment["root"] != ROOT or assignment["arm"] not in ARMS:
                continue
            process, = [item for item in records if item["run"] == assignment["run"]]
            launches = [item for item in inputs["cost"]["launches"] if item["run"] == assignment["run"]]
            observed.append(observed_process(bridge, legacy, public, assignment, process, launches))
        by_arm = {row["arm"]: row for row in observed}
        assert by_arm["schedule_broadcast"]["requests"] == ROUTES
        assert by_arm["frozen_r21"]["requests"] == ["registry"] + (ROUTES if falls_back else [])
        expected = {"disposition": "select", "day": 80}
        assert by_arm["frozen_r21"]["serialized_source"] == (None if stops else expected)
        assert by_arm["schedule_broadcast"]["serialized_source"] == expected
        charged = invoke(binary, folder / "admitted", seal(inputs, records))
        assert charged == (97 if falls_back else 94)
        summary[name] = {"charged": charged, "observed": observed}
        if falls_back:
            def mutate(label, phase, edit, issue):
                altered = copy.deepcopy(records)
                chosen, = [row for row in altered if row["run"].endswith(f".frozen_r21.{ROOT}")]
                invocations = chosen["frozen"]["invocations"]
                selected = next(receipt for receipt in invocations if receipt["phase"] == phase)
                edit(chosen, selected)
                assert invoke(binary, folder / label, seal(inputs, altered), expect_rejected=issue) == 97

            def rewrite_input(receipt, edit):
                original = json.loads(receipt["input_json"])
                edit(original["rows"][0])
                receipt["input_json"] = encode(original).decode() + "\n"

            mutate("changed-route-input", "routes",
                   lambda _, receipt: rewrite_input(receipt, lambda case: case["routes"][0]["receipt"].update(day=81)),
                   "frozen_input_mismatch")
            mutate("rewritten-registry-claim", "registry",
                   lambda _, receipt: rewrite_input(receipt, lambda case: case["coverage"].update(tick=10)),
                   "frozen_input_mismatch")
            mutate("foreign-binary", "directory",
                   lambda chosen, _: chosen["frozen"].update(binary_sha256="0" * 64), "frozen_identity_mismatch")
            mutate("unexpected-phase", "registry", lambda _, receipt: receipt.update(phase="routes"),
                   "frozen_phase_mismatch")
            summary["refusals"] = ["changed-route-input", "rewritten-registry-claim",
                                    "foreign-binary", "unexpected-phase"]
        if stops:
            assert by_arm["frozen_r21"]["phases"] == ["directory"]
            report = json.loads((folder / "admitted/stdout.json").read_bytes())["report"]["cells"][0]
            assert report["compared"] == [] and report["disposition"] == "inconclusive"
            assert report["arms"]["frozen_r21"]["source_unresolved_ids"] == [ROOT]
            extra = copy.deepcopy(records)
            chosen, = [row for row in extra if row["run"].endswith(f".frozen_r21.{ROOT}")]
            invocation, = chosen["frozen"]["invocations"]
            chosen["frozen"]["invocations"].append({**invocation, "phase": "registry"})
            assert invoke(binary, folder / "invocation-after-stop", seal(inputs, extra),
                          expect_rejected="frozen_phase_mismatch") == charged
            summary["refusals"].append("invocation-after-stop")
    (dest / "summary.json").write_bytes(encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

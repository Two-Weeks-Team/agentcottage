"""Replay the assigned baseline launches against the disclosed, ordered broker receipts."""

from collections import Counter, defaultdict
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import shlex
import sys


DEVELOPMENT = Path("docs/research/development")
ARMS = {"frozen_r21": "selective", "schedule_broadcast": "schedule_broadcast"}
FROZEN_BINARY = "9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83"
ADAPTER = "c5a959ecf2d45f0e7468644a724823a67c9937cf70f306263dadc6e92f4e2dbe"


def digest(raw):
    return sha256(raw).hexdigest()


def module(label, path):
    spec = importlib.util.spec_from_file_location(label, path)
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


def read(folder, name):
    return json.loads((folder / f"{name}.json").read_bytes())


def replay_run(bridge, capture, frozen, assignment, directory, launches, process):
    assert len(launches) == len(process["reads"])
    assert digest(directory.encode()) == assignment["directory_sha256"] == process["startup_sha256"]
    confirmed = list(zip(launches, process["reads"], strict=True))
    matched = []
    mismatches = []

    def dispatch(kind, endpoint):
        observed = {"channel": "registry" if kind == "registry" else "route", "endpoint": endpoint}
        position = len(matched)
        recorded = None
        if position < len(confirmed):
            launch, readback = confirmed[position]
            raw_request = launch["request_json"]
            assert readback["request_sha256"] == digest(raw_request.encode())
            parsed = json.loads(raw_request)
            recorded = {key: parsed[key] for key in ("channel", "endpoint")}
        if recorded != observed:
            mismatches.append({"planned_by_frozen_adapter": observed, "next_archived_attempt": recorded})
            return {"status": "invalid"}
        matched.append(observed)
        reply = json.loads(readback["consumed_json"])
        assert not reply["stop"]
        if kind == "registry":
            return {"status": "delivered", "body": reply["registry_coverage"]}
        return {"status": "delivered", "body": reply["route_reply"]["receipt"]}

    bridge.subprocess = capture
    projection = bridge.project(frozen, json.loads(directory), ARMS[assignment["arm"]], dispatch)
    invocations = capture.invocations
    for phase, child in zip(projection["phases"], invocations, strict=True):
        assert child["exit_code"] == 0 and not child["stderr"]
        assert phase["input_sha256"] == digest(child["input_json"].encode())
        child["phase"] = phase["phase"]
    assert invocations[0]["phase"] == "directory"
    initial, = json.loads(invocations[0]["input_json"])["rows"]
    assert initial["coverage"] is None and all(row["receipt"] is None for row in initial["routes"])
    assert initial["false_claim_day"] is None and initial["observer_fault"] == "none"
    record = {"run": assignment["run"], "arm": assignment["arm"], "root": assignment["root"],
              "matched_archived_attempts": matched, "mismatches": mismatches, "invocations": invocations,
              "directory_sha256": assignment["directory_sha256"], "registry_lookups_at_startup":
                  projection["phases"][0]["inquiry"]["registry_lookups"], "completed": not mismatches}
    if mismatches:
        assert projection["error"] == "invalid broker reply" and projection["inquiry"] is None
        return record
    assert projection["error"] is None and len(matched) == len(confirmed)
    inquiry = projection["inquiry"]
    previous = json.loads(process["terminal_json"])
    assert [request["endpoint"] for request in projection["requests"]] == previous["attempts"]
    assert inquiry["source"] == previous["source"] and inquiry["grant"] == previous["grant"]
    assert previous["case_id"] == assignment["root"]
    frozen_record = {"directory_json": directory, "binary_sha256": FROZEN_BINARY,
                     "adapter_sha256": ADAPTER, "invocations": invocations}
    if process["interface"] == "frozen_r21":
        assert frozen_record == process["frozen"]
    process.update(interface="frozen_r21", frozen=frozen_record)
    return record


def main():
    binary, frozen, adapter, orig, output = (Path(arg).resolve() for arg in sys.argv[1:])
    assert digest(frozen.read_bytes()) == FROZEN_BINARY and digest(adapter.read_bytes()) == ADAPTER
    fixture = module("comparator_fixture", DEVELOPMENT / "independent-comparator-admission/replay.py")
    bridge = module("frozen_bridge", adapter)
    cold, fixtures = fixture.cold, fixture.fixtures
    raw, inventory, _, effects = cold.archive_input(cold.COLD, "proof-replayed")
    prior = read(orig, "stdout")
    plan = read(orig, "joint-plan")
    data = {name: json.loads(raw_value) for name, raw_value in raw.items()}
    processes = {row["run"]: row for row in data["source"]["processes"]}
    assignments = data["cost"]["assignments"]
    directories = {row["root"]: json.loads(processes[row["run"]]["startup_json"])["directory_json"]
                   for row in assignments if row["arm"] == "candidate"}
    launches = defaultdict(list)
    for item in data["cost"]["launches"]:
        if item["phase"] == "during_episode":
            launches[item["run"]].append(item)
    records = []
    for assigned in assignments:
        if assigned["arm"] in ARMS:
            process = processes[assigned["run"]]
            capture = fixtures.frozen_fixture.Capture(frozen)
            records.append(replay_run(bridge, capture, frozen, assigned, directories[assigned["root"]],
                                      launches[assigned["run"]], process))
    completed = Counter(row["arm"] for row in records if row["completed"])
    assert len(records) == 24 and completed == {"schedule_broadcast": 12, "frozen_r21": 9}
    incomplete = [row for row in records if not row["completed"]]
    assert {row["root"] for row in incomplete} == {f"public-closure-{index}" for index in (1, 2, 3)}
    for row in incomplete:
        assert not row["matched_archived_attempts"] and len(row["invocations"]) == 1
        mismatch, = row["mismatches"]
        assert mismatch["planned_by_frozen_adapter"] == {"channel": "registry", "endpoint": "registry"}
        assert mismatch["next_archived_attempt"]["channel"] == "route"

    fixtures.sign_process(data)
    updated = {**raw, "source": fixture.encode(data["source"])}
    observation, freeze, keys, _ = fixture.declarations(raw)
    fixture.sign_rows(observation, freeze, keys, updated)
    assert freeze == plan["freeze"]
    plan["comparator_capture_sha256"] = fixture.pin(observation)
    signed = cold.seal(plan, effects, fixture.composed.runtime_pins(updated), fixture.DOMAIN)
    inputs = {**updated, "inventory": inventory, **signed, "comparator-startup": fixture.encode(observation)}
    receipt = fixture.composed.invoke(binary, output, fixture.COMMAND, inputs)
    pins = {name: digest(raw_input) for name, raw_input in inputs.items()}
    argv = [str(binary), fixture.COMMAND]
    for name, pin in pins.items():
        argv.extend((str(output / f"{name}.json"), pin))
    (output / "command.txt").write_text(shlex.join(argv) + "\n")
    scored = fixture.composed.report(receipt)
    assert scored["coverage"] == prior["coverage"] and scored["coverage"]["confirmed_attempts"] == 98
    assert scored["joint"] == prior["joint"] and scored["joint"]["assigned"] == 48
    assert scored["cold_start"]["observed_proof_free_startups"] == 33
    assert scored["cold_start"]["attested_comparator_startups"] == 12
    assert scored["report"]["primary_inconclusive"] == 99 and not fixture.composed.completed_cell(scored)["compared"]
    opaque = [row["run"] for row in scored["cold_start"]["runs"] if row["boundary"] == "opaque_startup"]
    assert sorted(opaque) == sorted(row["run"] for row in incomplete)
    registry_commitments = {row["root"]: row["available_claim_sha256"]
                            for row in json.loads(inventory)["inventory"]["roots"]}
    incomplete_commitments = {row["root"]: registry_commitments[row["root"]] for row in incomplete}
    covered_attempts = Counter(row["arm"] for row in records if row["completed"]
                               for _ in row["matched_archived_attempts"])
    assert covered_attempts == {"schedule_broadcast": 26, "frozen_r21": 13}
    summary = {"scope": "project_internal_disclosed_frozen_baseline_startup_replay", "confirmed_charges": 98,
               "reproduced_schedule": completed["schedule_broadcast"], "reproduced_frozen": completed["frozen_r21"],
               "actual_child_invocations": sum(len(row["invocations"]) for row in records), "missing_registry": opaque,
               "covered_archived_attempts_by_arm": dict(covered_attempts),
               "inventory_claim_digest_without_observed_registry_reply": incomplete_commitments,
               "observed_proof_free": 33, "attested_comparator_fixture_rows": 12, "h2_assigned": 48,
               "h2_equal_to_original": True, "primary_inconclusive": 99, "exit": receipt.returncode,
               "source_sha256_before": digest(raw["source"]), "input_sha256": pins,
               "stdout_sha256": digest(receipt.stdout)}
    (output / "baseline-processes.json").write_bytes(fixture.encode(records) + b"\n")
    (output / "first.json").write_bytes(fixture.encode(summary) + b"\n")
    print(fixture.encode({key: value for key, value in summary.items() if key != "input_sha256"}).decode())


if __name__ == "__main__":
    main()

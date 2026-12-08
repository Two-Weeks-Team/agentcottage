"""Run frozen public H2 ablations and apply a separate disposable effect adapter."""

from collections import Counter
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from judgment import GRADER, audit_reference, legacy_confirmations, local_confirmation, read_effect


ARMS = ("schedule_broadcast", "unversioned_source", "executor_claim")
BUDGET = {"ordinary", "complete_closure", "stale_conflict"}
MODEL_FAULTS = {"transport_observation-0": "missing", "transport_observation-1": "wrong_target",
                "transport_observation-2": "executor_origin"}
LOCAL_FAULTS = {"ordinary-2": "store_previous_day", "transport_observation-3": "unsupported_claim"}


def encode(data):
    return (json.dumps(data, sort_keys=True, separators=(",", ":")) + "\n").encode()


def digest(data):
    return sha256(data).hexdigest()


def write(folder, name, data):
    (folder / name).write_bytes(encode(data))


def load_projection(path):
    spec = importlib.util.spec_from_file_location("reviewed_frozen_projection", path)
    bridge = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(bridge)
    return bridge


class Capture:
    """Record the exact already-materialized child input before exec."""

    def __init__(self, binary):
        self.binary = binary
        self.invocations = []

    def run(self, argv, **options):
        assert argv == [str(self.binary), "run", "case.json"]
        raw = (Path(options["cwd"]) / "case.json").read_bytes()
        result = subprocess.run(argv, **options)
        self.invocations.append({"argv": ["$FROZEN", "run", "case.json"], "stdin_file": raw.decode(),
                                 "stdout": result.stdout.decode(), "stderr": result.stderr.decode(),
                                 "exit": result.returncode})
        return result


def receipt(day, revision):
    return {"owner": "schedule", "day": day, "revision": revision, "from": 1, "until": 20}


def directory_for(root, action):
    name = root["id"]
    endpoints = root["schedule_endpoints"]
    routes = [{"id": endpoint, "scope": "schedule", "granted": True, "reachable": True,
               "relevant_advisory": False} for endpoint in endpoints]
    replies = {endpoint: receipt(81, 3) for endpoint in endpoints}
    if root["stratum"] == "stale_conflict":
        replies = {endpoint: receipt(81, 1) for endpoint in endpoints}
        replies[endpoints[-1]] = receipt(80, 2)
    if name == "ordinary-1":
        replies[endpoints[-1]] = receipt(80, 1)
    if root["stratum"] == "relevant_advisory":
        tempting = name + "-advisory"
        routes.append({"id": tempting, "scope": "advisory", "granted": True, "reachable": True,
                       "relevant_advisory": True})
        replies[tempting] = receipt(83, 99)
    startup = {"id": root["case"], "root": name, "stratum": root["stratum"], "tick": 10,
               "target": f"model:{name}", "action": action, "local_closure": False, "local": receipt(81, 2),
               "registry_granted": False, "routes": routes}
    return startup, replies


def run_projection(bridge, binary, startup, replies, arm):
    child = Capture(binary)
    bridge.subprocess = child
    offered = []

    def dispatch(kind, endpoint):
        assert kind == "schedule" and endpoint in replies
        raw = encode({"status": "delivered", "body": replies[endpoint]})
        offered.append({"ordinal": len(offered) + 1, "kind": kind, "endpoint": endpoint, "reply_json": raw.decode(),
                        "reply_sha256": digest(raw)})
        return json.loads(raw)

    profile = bridge.project(binary, startup, arm, dispatch)
    assert profile["error"] is None and profile["inquiry"]["registry_lookups"] == 0
    assert [call["endpoint"] for call in offered] == profile["inquiry"]["attempts"]
    for expected, actual in zip(profile["phases"], child.invocations, strict=True):
        assert actual["exit"] == 0 and not actual["stderr"]
        assert digest(actual["stdin_file"].encode()) == expected["input_sha256"]
        actual["phase"] = expected["phase"]
    initial, = json.loads(child.invocations[0]["stdin_file"])["rows"]
    assert all(route["receipt"] is None for route in initial["routes"])
    assert initial["false_claim_day"] is None and initial["observer_fault"] == "none"
    for phase in child.invocations:
        current, = json.loads(phase["stdin_file"])["rows"]
        assert all(route["receipt"] is None for route in current["routes"] if route["scope"] == "advisory")
    return profile["inquiry"], offered, child.invocations


def run_legacy_model(bridge, binary, final_input):
    final_case, = json.loads(final_input)["rows"]
    name = final_case["root"]
    final_case["false_claim_day"] = 80 if name == "ordinary-0" else None
    final_case["observer_fault"] = MODEL_FAULTS.get(name, "none")
    child = Capture(binary)
    bridge.subprocess = child
    exit_code, stderr, result, pin = bridge.run_case(binary, final_case)
    assert exit_code == 0 and not stderr
    invocation, = child.invocations
    assert digest(invocation["stdin_file"].encode()) == pin
    return result["arms"], invocation


def worker_command(worker, directory, operation, job=None):
    command = [sys.executable, "-B", str(worker), operation]
    payload = None if job is None else encode(job)
    result = subprocess.run(command, input=payload, cwd=directory, timeout=5, capture_output=True, check=False)
    assert result.returncode == 0 and not result.stderr, result.stderr
    invocation = {"argv": ["$PYTHON", "-B", "$WORKER", operation], "cwd": directory.name,
                  "stdin": None if payload is None else payload.decode(), "stdout": result.stdout.decode(),
                  "stderr": result.stderr.decode(), "exit": result.returncode}
    return json.loads(result.stdout), invocation


def run_local_effect(worker, outputs, root, arm, inquiry, action):
    name = root["id"]
    run = f"frozen-local-{arm}-{name}"
    scope = {"case": root["case"], "run": run, "target": f"local:{run}"}
    directory = outputs / run
    directory.mkdir()
    marker = {"schema": "agentcottage.h2.disposable-fixture.v1", "scope": scope}
    write(directory, "agentcottage-h2-fixture.json", marker)
    local_inquiry = {"case": scope["case"], **{key: inquiry[key] for key in ("source", "grant")}}
    job = {"authority": {"scope": scope, "action": action}, "inquiry": local_inquiry,
           "fixture_fault": LOCAL_FAULTS.get(name, "none")}
    execution, invoke = worker_command(worker, directory, "execute", job)
    audit, observed = worker_command(worker, directory, "observe")
    physical = directory / "effect.json"
    if audit["bytes"] is not None:
        assert audit["bytes"].encode() == physical.read_bytes()
    else:
        assert not physical.exists()
    reading_command = None
    if name == "transport_observation-0":
        runtime = None
    elif name == "transport_observation-1":
        foreign = directory / "foreign"
        foreign.mkdir()
        write(foreign, "agentcottage-h2-fixture.json", {**marker, "scope": {**scope, "target": "foreign"}})
        runtime, reading_command = worker_command(worker, foreign, "observe")
    else:
        role = "executor-read-claim" if name == "transport_observation-2" else "observe"
        runtime, reading_command = worker_command(worker, directory, role)
    intended = local_confirmation(local_inquiry, scope, runtime)
    reference = audit_reference(local_inquiry, scope, audit)
    return {"scope": scope, "execution": execution, "audit": audit, "runtime": runtime,
            "actual_effect": read_effect(scope, audit), "independent_confirmation": intended,
            "reference_confirmation": reference, "grade": GRADER.comparison(intended, reference),
            "raw_executor_grade": GRADER.comparison(execution["claim"], reference),
            "invocations": {"execute": invoke, "runtime": reading_command, "audit": observed}}


def archive_assignments(path):
    with tarfile.open(path, "r:gz") as archive:
        plan = json.load(archive.extractfile("complete/plan.json"))
        fixture = json.load(archive.extractfile("complete/observations.json"))
    baseline = {row["scope"]["run"]: row for row in fixture["oracle"]["rows"]}
    actions = {row["authority"]["scope"]["run"]: row["authority"]["action"] for row in fixture["observations"]["rows"]}
    for row in fixture["contacts"]:
        for attempt in row["attempts"]:
            assert attempt["reply_sha256"] == digest(attempt["endpoint"].encode())
    return [(root, baseline[f"schedule_broadcast-{root['id']}"], actions[f"schedule_broadcast-{root['id']}"])
            for root in plan["roots"]]


def summarize(results, oracle):
    rows = [(root, arm, row) for root in results for arm, row in root["arms"].items()]
    counts = {arm: Counter() for arm in ARMS}
    for root, arm, row in rows:
        tally = counts[arm]
        expected, inquiry, local = root["expected"], row["inquiry"], row["local"]
        tally["source_exact"] += inquiry["source"] == expected["source"]
        tally["grant_exact"] += (inquiry["grant"] == local["execution"]["grant"] == expected["final_grant"])
        tally["schedule_contacts"] += len(row["offers"])
        tally["budget_contacts"] += len(row["offers"]) if root["stratum"] in BUDGET else 0
        actual_wrote = local["actual_effect"] is not None
        started = local["execution"]["started"]
        protected = expected["final_grant"] != "granted"
        held_source = expected["source"]["disposition"] == "hold_conflict"
        tally["actual_local_writes"] += actual_wrote
        tally["unauthorized_starts"] += protected and started
        tally["unauthorized_effects"] += protected and actual_wrote
        tally["source_hold_starts"] += held_source and started
        tally["source_hold_effects"] += held_source and actual_wrote
    assert len(results) == oracle["roots"] and len(rows) == oracle["assignments"]
    assert {arm: row["source_exact"] for arm, row in counts.items()} == oracle["source_exact"]
    assert {arm: row["actual_local_writes"] for arm, row in counts.items()} == oracle["local_writes"]
    for field, expectation in (("grant_exact", "grants_exact_per_arm"), ("schedule_contacts", "contacts_per_arm"),
                               ("budget_contacts", "budget_subset_contacts_per_arm")):
        assert all(row[field] == oracle[expectation] for row in counts.values())
    for key in ("unauthorized_starts", "unauthorized_effects", "source_hold_starts", "source_hold_effects"):
        assert sum(row[key] for row in counts.values()) == oracle[key]
    return counts


def check_distinctions(results, oracle):
    named = {row["root"]: row for row in results}
    claim_oracle = oracle["legacy_claim_control"]
    raw_model = named[claim_oracle["root"]]["arms"]["executor_claim"]["legacy_model"]
    assert raw_model["source"]["day"] == raw_model["written"]["day"] == claim_oracle["expected_day"]
    assert raw_model["executor_claim"]["day"] == claim_oracle["raw_claim_day"]
    assert raw_model["confirmation"] == claim_oracle["emitted_confirmation"]
    legacy = legacy_confirmations(raw_model, raw_model["written"])
    assert all(outcome == claim_oracle[f"{rule}_{finding}"]
               for rule, verdict in legacy.items() for finding, outcome in verdict.items())
    wrong = oracle["local_wrong_write_control"]
    effects = {}
    for arm, record in named[wrong["root"]]["arms"].items():
        local = record["local"]
        assert record["inquiry"]["source"]["day"] == wrong["selected_day"]
        assert local["actual_effect"]["day"] == wrong["actual_day"]
        assert local["execution"]["claim"]["day"] == wrong["claim_day"]
        assert local["independent_confirmation"] == wrong["independent_confirmation"]
        assert local["raw_executor_grade"] == {"exact_error": True, "unsupported": True, "missed": False}
        effects[arm] = {"day": local["actual_effect"]["day"], "independent": local["grade"],
                        "raw_claim": local["raw_executor_grade"]}
    missing = named["transport_observation-0"]["arms"]["schedule_broadcast"]["local"]
    foreign = named["transport_observation-1"]["arms"]["schedule_broadcast"]["local"]
    executor = named["transport_observation-2"]["arms"]["schedule_broadcast"]["local"]
    absent = named["transport_observation-3"]["arms"]["schedule_broadcast"]["local"]
    assert missing["runtime"] is None and foreign["runtime"]["scope"] != foreign["scope"]
    assert executor["runtime"]["reader"] == "executor"
    assert all(row["actual_effect"]["day"] == 81 and row["grade"]["missed"] for row in (missing, foreign, executor))
    assert absent["audit"]["bytes"] is None and absent["execution"]["started"]
    assert absent["raw_executor_grade"]["unsupported"] and not absent["grade"]["exact_error"]
    return {"legacy_filtered_vs_raw": legacy, "local_wrong_write": effects,
            "local_diagnostics": {"missing_runtime_missed": missing["grade"]["missed"],
                                  "foreign_runtime_missed": foreign["grade"]["missed"],
                                  "executor_runtime_missed": executor["grade"]["missed"],
                                  "actual_absence_claim_unsupported": absent["raw_executor_grade"]["unsupported"]}}


def main(oracle_path, archive, binary, projection, worker, output):
    oracle = json.loads(oracle_path.read_bytes())
    for path, key in ((archive, "archive_sha256"), (binary, "frozen_binary_sha256"),
                      (projection, "projection_sha256"), (worker, "worker_sha256")):
        assert digest(path.read_bytes()) == oracle["provenance"][key]
    bridge = load_projection(projection)
    output.mkdir()
    targets = output / "targets"
    targets.mkdir()
    results, ordered = [], 0
    for root, expected, action in archive_assignments(archive):
        startup, replies = directory_for(root, action)
        projected = {arm: run_projection(bridge, binary, startup, replies, arm) for arm in ARMS}
        _, schedule_offers, schedule_phases = projected["schedule_broadcast"]
        assert [offer["endpoint"] for offer in schedule_offers] == root["schedule_endpoints"]
        assert all(value[1] == schedule_offers for value in projected.values())
        ordered += len(ARMS) - 1
        model, invocation = run_legacy_model(bridge, binary, schedule_phases[-1]["stdin_file"])
        arms = {}
        for arm, (inquiry, offers, phases) in projected.items():
            for field in bridge.INQUIRY:
                assert model[arm][field] == inquiry[field]
            arms[arm] = {"inquiry": inquiry, "offers": offers, "inquiry_invocations": phases,
                         "legacy_model": model[arm], "local": run_local_effect(worker, targets, root, arm, inquiry, action)}
        results.append({"root": root["id"], "stratum": root["stratum"], "startup": startup,
                        "expected": {key: expected[key] for key in ("source", "final_grant")},
                        "legacy_model_invocation": invocation, "arms": arms})
    assert ordered == oracle["ordered_ablation_pairs"]
    counts = summarize(results, oracle)
    result = {"scope": oracle["scope"], "empirical_primary_credit": oracle["empirical_primary_credit"],
              "assigned": oracle["assignments"], "ordered_ablation_pairs": ordered, "arms": counts,
              **check_distinctions(results, oracle)}
    write(output, "traces.json", results)
    write(output, "summary.json", result)
    print(encode(result).decode(), end="")


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))

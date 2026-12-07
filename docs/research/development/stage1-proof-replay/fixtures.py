"""Generate public receipts and capture actual candidate and proof preparation processes."""

import importlib.util
import json
from pathlib import Path
import select
import subprocess

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

DEVELOPMENT = Path("docs/research/development")


def load(name, relative):
    spec = importlib.util.spec_from_file_location(name, DEVELOPMENT / relative)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


frozen_fixture = load("frozen_fixture", "h1-frozen-input/replay.py")
source = frozen_fixture.source
encode, digest, pin, sign = source.encode, source.digest, source.pin, source.sign
transport = source.transport
ROOT = frozen_fixture.ROOT
PREPARATION_ENDPOINT = "registry-fixture"


def write(path, data):
    path.write_bytes(data)
    return path


def receipt(day=80):
    return {"owner": "schedule", "revision": 1, "day": day, "from": 1, "until": 20}


def directory_for(root, closure):
    data = {
        "id": root["id"], "root": f'public-common-{root["id"]}', "target": "fixture-target",
        "stratum": "ordinary", "tick": 10,
        "action": {"granted": True, "epoch": 4, "current_epoch": 4, "conflicting": False},
        "local_closure": closure, "registry_granted": closure,
        "local": receipt() if closure or root["id"].startswith("public-held-") else None,
        "routes": [{"id": route, "scope": "schedule", "granted": True, "reachable": True,
                    "relevant_advisory": False} for route in root["schedule_endpoints"]],
    }
    return data


def prepare(binary, directories, closure, candidate, output):
    output.mkdir()
    private = {
        root: {"schema": "agentcottage.h1.coverage-capture.v1", "case_id": root,
               "root": directories[root]["root"], "target": "fixture-target", "tick": 10,
               "grant_epoch": 4, "authority_ref": f"public-prep-{root}",
               "readbacks": [{"route": route["id"], "source_ref": f'public-observation-{route["id"]}',
                              "snapshot_tick": 10, "outcome": {"state": "receipt", "receipt": receipt()}}
                             for route in directories[root]["routes"]]}
        for root in closure
    }
    keys = {role: Ed25519PrivateKey.from_private_bytes(bytes([41 + role]) * 32) for role in range(1, 4)}
    trust = encode({"schema": "agentcottage.h1.snapshot-trust.v1", "profile": "public-shared-proof",
                    "evidence": "development_fixture",
                    "witnesses": [{"role": role, "actor_ref": f"public-shared-witness-{role}",
                                   "public_key_hex": key.public_key().public_bytes_raw().hex()}
                                  for role, key in keys.items()],
                    "snapshots": [{"case_id": root, "snapshot_sha256": pin(value),
                                   "authority_ref": value["authority_ref"], "grant_epoch": 4,
                                   "valid_from_tick": 10, "expires_at_tick": 11}
                                  for root, value in private.items()]})
    trust_file = write(output / "trust.json", trust)
    ready, calls = {}, []
    for root, capture in private.items():
        case = {**directories[root], "coverage": None, "observer_fault": "none",
                "false_claim_day": None,
                "routes": [{**route, "receipt": None} for route in directories[root]["routes"]]}
        for kind in (("acquire", "refresh") if root == ROOT else ("acquire",)):
            label = f"{root}-{kind}"
            folder = output / label
            folder.mkdir()
            directory_file = write(folder / "directory.json", encode(case))
            capture_file = write(folder / "readbacks.json", encode(capture))
            launch = additional(label, candidate[root], PREPARATION_ENDPOINT, kind,
                                "before_episode", "local-coverage-prepare")
            request = json.loads(launch["request_json"])
            request["sequence"] = 2 if kind == "refresh" else 1
            write(folder / "request.json", encode(request))
            result = subprocess.run(
                [str(binary), "prepare-h1-coverage", str(directory_file), pin(case),
                 str(trust_file), digest(trust), str(capture_file)],
                capture_output=True, timeout=6, check=False)
            write(folder / "stdout.json", result.stdout)
            write(folder / "stderr.log", result.stderr)
            write(folder / "exit.txt", f"{result.returncode}\n".encode())
            assert result.returncode == 0 and not result.stderr
            prepared = json.loads(result.stdout)["prepared"]
            assert prepared["checked_routes"] == len(case["routes"])
            statement = prepared["statement"].encode()
            attachments = [{"witness": role, "signature_hex": keys[role].sign(statement).hex()}
                           for role in (2, 3)]
            calls.append({"id": label, "root": root, "kind": kind,
                          "request_sha256": pin(request), "stdout_sha256": digest(result.stdout),
                          "statement_sha256": digest(statement)})
            ready[root] = attachments
    write(output / "observed-calls.json", encode(calls))
    return trust, ready, calls


def event_for(launch, assignment, *, outcome="delivered"):
    request = json.loads(launch["request_json"])
    return {"run": assignment["run"], "channel": request["channel"], "units": 1,
            "nonce": request["nonce"], "request_sha256": pin(request), "event": {
                "id": launch["id"], "kind": launch["kind"], "endpoint": request["endpoint"],
                "payer": assignment["arm"], "root": assignment["root"],
                "operation": launch["operation"], "attempt": 1, "phase": launch["phase"],
                "outcome": outcome, "authorization": "current"}}


def additional(ident, assigned, endpoint, kind, phase, operation):
    raw = {"schema": "agentcottage.broker-request-development.v1", "scope_sha256": assigned["directory_sha256"],
           "sequence": 1, "channel": "route" if kind == "schedule" else "registry",
           "endpoint": endpoint, "nonce": digest(("proof-development-" + ident).encode())}
    return {"id": ident, "run": assigned["run"], "phase": phase, "kind": kind, "operation": operation,
            "retry_of": None, "request_json": encode(raw).decode()}


def bind_runs(inputs, directories, calls):
    cost = inputs["cost"]
    cell, = inputs["runs"]["cells"]
    old_key = cell["key"]
    key = {**old_key, "mask": 1}
    name = cell["policy"]["profile"].replace("0000", "0001")
    cell["key"] = key
    for part in ("meter", "policy", "allocation"):
        cell[part]["profile"] = name
    old_preparation = {row["id"] for row in cost["launches"] if row["phase"] == "before_episode"}
    cost["launches"] = [row for row in cost["launches"] if row["id"] not in old_preparation]
    meter = {row["event"]["id"]: row for row in cost["meter"] if row["event"]["id"] not in old_preparation}
    allocations = {row["request_id"]: row for row in cell["allocation"]["rows"]
                   if row["request_id"] not in old_preparation}
    remap = {row["run"]: row["run"].replace("0000", "0001") for row in cost["assignments"]}
    for assignment in cost["assignments"]:
        assignment.update(run=remap[assignment["run"]], key=key,
                          directory_sha256=pin(directories[assignment["root"]]))
    assigned_by_run = {row["run"]: row for row in cost["assignments"]}
    candidate = {row["root"]: row for row in cost["assignments"] if row["arm"] == "candidate"}
    for launch in cost["launches"]:
        launch["run"] = remap[launch["run"]]

    second_route = directories[ROOT]["routes"][1]["id"]
    extra = additional("public-first-loss-second-query", candidate[ROOT], second_route, "schedule",
                       "during_episode", "inquiry")
    first_query = next(index for index, row in enumerate(cost["launches"]) if row["run"] == candidate[ROOT]["run"])
    cost["launches"].insert(first_query + 1, extra)
    meter[extra["id"]] = event_for(extra, candidate[ROOT])
    allocations[extra["id"]] = {"request_id": extra["id"], "beneficiaries": ["candidate"]}
    for row in cell["policy"]["rows"]:
        if row["arm"] == "candidate" and row["root"].startswith("public-closure-"):
            row["relied_on_proof"] = True
        if row["arm"] == "candidate" and row["root"] == ROOT:
            row["attempts"].append({"id": extra["id"], "kind": "schedule", "endpoint": second_route})

    preparation = []
    for call in calls:
        assigned = candidate[call["root"]]
        launch = additional(call["id"], assigned, PREPARATION_ENDPOINT, call["kind"], "before_episode",
                            "local-coverage-prepare")
        preparation.append(launch)
        meter[launch["id"]] = event_for(launch, assigned)
        allocations[launch["id"]] = {"request_id": launch["id"], "beneficiaries": ["candidate"]}
    cost["launches"] = preparation + cost["launches"]
    cost["meter"] = [meter[launch["id"]] for launch in cost["launches"]]
    cell["meter"]["requests"] = [item["event"] for item in cost["meter"]]
    cell["allocation"]["rows"] = [allocations[launch["id"]] for launch in cost["launches"]]
    cost["allocation_pins"] = [{"key": key, "sha256": pin(cell["allocation"])}]

    streams = {channel: [] for channel in transport.CHANNELS}
    sequences = {}
    for position, launch in enumerate(cost["launches"], 1):
        scope = launch["run"], launch["phase"]
        sequence = sequences.get(scope, 0) + 1
        sequences[scope] = sequence
        assigned = assigned_by_run[launch["run"]]
        request = json.loads(launch["request_json"])
        request.update(scope_sha256=assigned["directory_sha256"], sequence=sequence)
        launch["request_json"] = encode(request).decode()
        item = meter[launch["id"]]
        item.update(run=launch["run"], request_sha256=pin(request))
        stream = streams[item["channel"]]
        stream.append({"index": len(stream) + 1, "observed_ms": 1000 + position, "run": launch["run"],
                       "phase": launch["phase"], "request_json": launch["request_json"],
                       "disposition": {"state": "attempted", "dispatch_ordinal": sequence,
                                       "outcome": item["event"]["outcome"]}})
    for signed in inputs["observations"]["streams"]:
        stream = signed["stream"]
        stream["entries"] = streams[stream["channel"]]
        stream["entries_sha256"] = pin(stream["entries"])
        stream["closing_index"] = len(stream["entries"])
        signed["signature"] = sign(transport.OBS_KEY, "transport_observer", stream,
                                   "agentcottage.h1.transport-coverage-signature.v2",
                                   pin(inputs["plan"]), pin(inputs["scope"]), pin(inputs["roster"]))
    inputs["source-scope"]["assignments_sha256"] = pin(cost["assignments"])


def sign_cost(inputs):
    capture = inputs["cost"]
    payloads = (capture["assignments"], capture["launches"],
                {"meter": capture["meter"], "allocation_pins": capture["allocation_pins"]})
    capture["signatures"] = {
        role: sign(transport.fixture.KEYS[role], role, item, "agentcottage.h1.physical-cost-signature.v2",
                   pin(inputs["plan"]), pin(inputs["roster"]), pin(inputs["runs"]))
        for role, item in zip(transport.fixture.ROLES, payloads)
    }


def sign_process(inputs):
    inputs["source"]["signature"] = sign(
        source.KEY, "process_observer", inputs["source"]["processes"],
        "agentcottage.h1.source-capture-signature.v1", pin(inputs["plan"]), pin(inputs["source-scope"]),
        pin(inputs["observations"]))


def read_at_dispatch(binary, folder, launch, broker_file, broker, directories, ready):
    request = json.loads(launch["request_json"])
    root = folder.name
    origin = f"source-fixture-{request['channel']}-{request['endpoint']}"
    if request["channel"] == "registry":
        routes = [row["id"] for row in directories[root]["routes"]]
        claim = {"case_id": root, "tick": 10, "revision": 1, "day": 80, "route_ids": routes}
        reply = {"status": "delivered_registry", "claim_json": encode(claim).decode(), "origin_ref": origin}
    else:
        route = request["endpoint"]
        routes = [row["id"] for row in directories[root]["routes"]]
        carrier = routes[1] if root == ROOT else routes[0]
        reply = {"status": "delivered_route", "origin_ref": origin,
                 "receipt": receipt(81 if root.startswith("public-held-") else 80),
                 "attachments": ready.get(root, []) if route == carrier else []}
    frame = encode({"schema": "agentcottage.broker-response-development.v1",
                    "scope_sha256": request["scope_sha256"], "sequence": request["sequence"],
                    "endpoint": request["endpoint"], "reply": reply}) + b"\n"
    statement = json.dumps({"domain": "agentcottage.broker-reply-signature.v1",
                            "request_sha256": pin(request), "roster_sha256": pin(broker),
                            "reply_sha256": digest(frame)}, separators=(",", ":")).encode()
    envelope = encode({"schema": "agentcottage.signed-broker-reply-development.v1",
                       "frame_json": frame.decode(), "signature_hex": source.key(origin).sign(statement).hex()}) + b"\n"
    request_file = write(folder / f'{pin(request)}.json', encode(request))
    received = subprocess.run(
        [str(binary), "validate-signed-broker-response-development", str(request_file),
         pin(request), str(broker_file), pin(broker)], input=envelope, capture_output=True, timeout=5, check=True)
    assert not received.stderr
    return {"request_sha256": pin(request), "envelope_json": envelope.decode(),
            "consumed_json": received.stdout.decode(), "child_input_json": None}


def launch_candidate(binary, run, directory, trust, launches, lookup, output):
    output.mkdir()
    startup = encode({"schema": "agentcottage.h1.pinned-stream-development.v1",
                      "directory_json": encode(directory).decode(), "trust_json": trust.decode()}) + b"\n"
    records, dispatches = [], []
    argv = [str(binary), "run-resilient-pinned-stream-development", "candidate", pin(directory), digest(trust)]
    with subprocess.Popen(argv, cwd=output, env={}, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as child:
        try:
            child.stdin.write(startup)
            child.stdin.flush()
            for launch in launches:
                assert select.select([child.stdout], [], [], 5)[0]
                dispatch = child.stdout.readline()
                request = json.loads(launch["request_json"])
                assert json.loads(dispatch) == {"type": "dispatch", "sequence": request["sequence"],
                                                "route": request["endpoint"]}
                read = lookup(launch)
                response = json.loads(read["consumed_json"])
                projected = encode({"sequence": request["sequence"], "route": request["endpoint"],
                                    "response": response["route_reply"]}) + b"\n"
                read["child_input_json"] = projected.decode()
                records.append(read)
                dispatches.append(dispatch.decode())
                child.stdin.write(projected)
                child.stdin.flush()
            terminal, stderr = child.communicate(timeout=5)
        finally:
            if child.poll() is None:
                child.kill()
                child.wait(timeout=5)
    assert child.returncode == 0 and not stderr
    terminal_value = json.loads(terminal)
    assert terminal_value["case_id"] == directory["id"]
    assert terminal_value["relied_on_proof"] == directory["local_closure"]
    record = {"run": run, "startup_sha256": pin(directory), "interface": "modern_stream",
              "startup_json": startup.decode(), "reads": records, "terminal_json": terminal.decode(),
              "exit_code": child.returncode, "stderr": stderr.decode()}
    write(output / "transcript.json", encode({"process": record, "dispatches": dispatches}))
    return record


def build(binary, frozen, adapter, initial, output):
    assert digest(frozen.read_bytes()) == frozen_fixture.FROZEN_PIN
    assert digest(adapter.read_bytes()) == frozen_fixture.BRIDGE_PIN
    spec = importlib.util.spec_from_file_location("pinned_r21_projection", adapter)
    bridge = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(bridge)
    output.mkdir()
    initial = {name: json.loads(value) for name, value in initial.items()}
    closure = [row["id"] for row in initial["plan"]["closure"]]
    directories = {root["id"]: directory_for(root, group == "closure")
                   for group in ("ordinary", "closure", "stale_or_conflict") for root in initial["plan"][group]}
    candidate = {row["root"]: {**row, "run": row["run"].replace("0000", "0001"),
                               "directory_sha256": pin(directories[row["root"]])}
                 for row in initial["cost"]["assignments"] if row["arm"] == "candidate"}
    trust, ready, calls = prepare(binary, directories, closure, candidate, output / "preparation")
    bind_runs(initial, directories, calls)
    prep_requests = {row["event"]["id"]: row["request_sha256"] for row in initial["cost"]["meter"]
                     if row["event"]["phase"] == "before_episode"}
    assert prep_requests == {row["id"]: row["request_sha256"] for row in calls}
    sign_cost(initial)

    broker = initial["broker"]
    broker_file = write(output / "broker.json", encode(broker))
    cell, = initial["runs"]["cells"]
    outcomes = {(row["arm"], row["root"]): row for row in cell["outcomes"]}
    groups = {}
    for launch in initial["cost"]["launches"]:
        if launch["phase"] == "during_episode":
            groups.setdefault(launch["run"], []).append(launch)
    processes = []
    for assigned in initial["cost"]["assignments"]:
        root, run, arm = (assigned[field] for field in ("root", "run", "arm"))
        folder = output / root
        folder.mkdir(exist_ok=True)
        launches = groups.get(run, [])
        lookup = lambda launch: read_at_dispatch(binary, folder, launch, broker_file, broker, directories, ready)
        if arm == "candidate":
            record = launch_candidate(binary, run, directories[root], trust, launches, lookup, folder / arm)
        else:
            reads = [lookup(launch) for launch in launches]
            outcome = outcomes[(arm, root)]
            terminal = {"type": "finished", "scope": "h1_streamed_development_inquiry_only", "case_id": root,
                        "source": outcome["source"], "grant": outcome["grant"],
                        "attempts": [json.loads(launch["request_json"])["endpoint"] for launch in launches]}
            record = {"run": run, "startup_sha256": assigned["directory_sha256"], "interface": "common_adapter",
                      "startup_json": None, "reads": reads, "terminal_json": encode(terminal).decode() + "\n",
                      "exit_code": 0, "stderr": ""}
            if root == ROOT and arm in frozen_fixture.ARMS:
                observed = frozen_fixture.observed_process(bridge, frozen, directories[root], assigned, record, launches)
                write(folder / f"{arm}-receipt.json", encode({"observed": observed, "record": record}))
        terminal = json.loads(record["terminal_json"])
        assert terminal["source"] == outcomes[(arm, root)]["source"]
        processes.append(record)
    initial["source"]["processes"] = processes
    sign_process(initial)
    inventory = {"schema": "agentcottage.h1.registry-inventory-development.v1",
                 "oracle_sha256": pin(initial["oracle"]), "endpoint": "registry", "roots": []}
    for root in closure:
        claim = {"case_id": root, "tick": 10, "revision": 1, "day": 80,
                 "route_ids": [row["id"] for row in directories[root]["routes"]]}
        inventory["roots"].append({"root": root, "directory_sha256": pin(directories[root]),
                                   "available_claim_sha256": pin(claim), "unavailable": "timeout"})
    encoded_inputs = {name: encode(value) for name, value in initial.items()}
    inventory_signature = sign(transport.fixture.KEYS["custodian"], "custodian", inventory,
                               "agentcottage.h1.registry-inventory-signature.v1",
                               pin(initial["plan"]), pin(initial["roster"]), pin(initial["broker"]))
    return initial, encode({"inventory": inventory, "signature": inventory_signature}), digest(trust), encoded_inputs

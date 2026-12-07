"""Exercise public H1 source admission after transport reconciliation."""

import copy
import hashlib
import importlib.util
import json
import subprocess
import sys
import tarfile
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

ROOT = Path("docs/research/development")
path = ROOT / "h1-transport-coverage" / "replay.py"
spec = importlib.util.spec_from_file_location("transport_fixture", path)
transport = importlib.util.module_from_spec(spec)
spec.loader.exec_module(transport)
encode, pin = transport.encode, transport.pin
digest = transport.fixture.digest
sign = transport.sign
KEY = Ed25519PrivateKey.from_private_bytes(b"\x35" * 32)
SCORE = "score-h1-crossed-source-admitted-development"


def key(actor):
    return Ed25519PrivateKey.from_private_bytes(hashlib.sha256(actor.encode()).digest())


def signer(actor, private_key):
    return {"actor_ref": actor, "public_key_hex": private_key.public_key().public_bytes_raw().hex()}


def fixture(binary, dest, archive, *, adapt=None, registry_claim=None):
    labels = ("plan", "oracle", "runs", "roster", "cost", "scope", "observations")
    with tarfile.open(archive, "r:gz") as source:
        inputs = {name: json.load(source.extractfile(f"complete/{name}.json")) for name in labels}
    if adapt is not None:
        adapt(inputs)
    plan_pin, roster_pin = pin(inputs["plan"]), pin(inputs["roster"])
    all_endpoints = {(row["channel"], row["event"]["endpoint"]) for row in inputs["cost"]["meter"]}
    prefix = "source-fixture"
    observer = f"{prefix}-broker-observer"
    broker = {
        "schema": "agentcottage.broker-roster-development.v1",
        "observer": signer(observer, key(observer)),
        "endpoints": [
            {"channel": channel, "endpoint": endpoint,
             "signer": signer(f"{prefix}-{channel}-{endpoint}", key(f"{prefix}-{channel}-{endpoint}"))}
            for channel, endpoint in sorted(all_endpoints)
        ],
    }
    broker_bytes = encode(broker)
    broker_pin = digest(broker_bytes)
    scope = {
        "schema": "agentcottage.h1.source-scope-development.v1",
        "plan_sha256": plan_pin,
        "cost_roster_sha256": roster_pin,
        "transport_scope_sha256": pin(inputs["scope"]),
        "assignments_sha256": pin(inputs["cost"]["assignments"]),
        "broker_roster_sha256": broker_pin,
        "observer": signer(f"{prefix}-process-observer", KEY),
    }
    (dest / "broker.json").write_bytes(broker_bytes)

    def build_envelope(launch, outcome):
        raw = launch["request_json"].encode()
        request = json.loads(raw)
        origin = f"{prefix}-{request['channel']}-{request['endpoint']}"
        if outcome in ("timeout", "unrecorded"):
            reply = {"status": outcome}
            origin = observer
        elif outcome == "empty":
            reply = {"status": "empty", "origin_ref": origin}
        elif request["channel"] == "registry":
            assert outcome == "delivered" and registry_claim is not None
            reply = {"status": "delivered_registry", "origin_ref": origin,
                     "claim_json": encode(registry_claim).decode()}
        else:
            assert outcome == "delivered" and request["channel"] == "route"
            reply = {"status": "delivered_route", "origin_ref": origin, "attachments": [],
                     "receipt": {"owner": "schedule", "revision": 2, "day": 80, "from": 1, "until": 20}}
        frame = encode({"schema": "agentcottage.broker-response-development.v1",
                        "scope_sha256": request["scope_sha256"], "sequence": request["sequence"],
                        "endpoint": request["endpoint"], "reply": reply}) + b"\n"
        statement = json.dumps({"domain": "agentcottage.broker-reply-signature.v1",
                                "request_sha256": digest(raw), "roster_sha256": broker_pin,
                                "reply_sha256": digest(frame)}, separators=(",", ":")).encode()
        envelope = encode({"schema": "agentcottage.signed-broker-reply-development.v1",
                           "frame_json": frame.decode(), "signature_hex": key(origin).sign(statement).hex()}) + b"\n"
        request_path = dest / "current-request.json"
        request_path.write_bytes(raw)
        result = subprocess.run([str(binary), "validate-signed-broker-response-development",
                                 str(request_path), digest(raw), str(dest / "broker.json"), broker_pin],
                                input=envelope, capture_output=True, timeout=4, check=True)
        request_path.unlink()
        assert not result.stderr
        normalized = json.loads(result.stdout)
        assert normalized["outcome"] == outcome
        return {"request_sha256": digest(raw), "envelope_json": envelope.decode(),
                "consumed_json": None if normalized["stop"] else result.stdout.decode(),
                "child_input_json": None}

    def source_records(bundle):
        meter = {row["event"]["id"]: row["event"]["outcome"] for row in bundle["cost"]["meter"]}
        result = []
        cell, = bundle["runs"]["cells"]
        decisions = {(row["arm"], row["root"]): row for row in cell["outcomes"]}
        for assignment in bundle["cost"]["assignments"]:
            launches = [row for row in bundle["cost"]["launches"] if row["run"] == assignment["run"]
                        and row["phase"] == "during_episode"]
            reads = [build_envelope(launch, meter[launch["id"]]) for launch in launches]
            decision = decisions.get((assignment["arm"], assignment["root"]))
            terminal = None if decision is None else encode({
                "type": "finished", "scope": "h1_streamed_development_inquiry_only",
                "case_id": decision["root"], "source": decision["source"], "grant": decision["grant"],
                "attempts": [json.loads(launch["request_json"])["endpoint"] for launch in launches],
            }).decode() + "\n"
            result.append({"run": assignment["run"], "startup_sha256": assignment["directory_sha256"],
                           "interface": "common_adapter", "startup_json": None,
                           "reads": reads, "terminal_json": terminal, "exit_code": 0 if terminal else 2,
                           "stderr": "" if terminal else "fixture stopped on unrecorded reply"})
        return result

    def resign_cost(bundle):
        cost = bundle["cost"]
        payloads = (cost["assignments"], cost["launches"],
                    {"meter": cost["meter"], "allocation_pins": cost["allocation_pins"]})
        cost["signatures"] = {
            role: sign(transport.fixture.KEYS[role], role, item,
                       "agentcottage.h1.physical-cost-signature.v2", plan_pin, roster_pin, pin(bundle["runs"]))
            for role, item in zip(transport.fixture.ROLES, payloads)
        }

    def source_bundle(bundle, records, scope_doc=scope, process_key=KEY):
        attestation = sign(process_key, "process_observer", records,
                           "agentcottage.h1.source-capture-signature.v1",
                           plan_pin, pin(scope_doc), pin(bundle["observations"]))
        return {**bundle, "source-scope": scope_doc, "broker": broker,
                "source": {"schema": "agentcottage.h1.source-observations-development.v1",
                           "processes": records, "signature": attestation}}

    return inputs, source_records, resign_cost, source_bundle, scope


def main():
    binary, dest, archive = (Path(arg).resolve() for arg in sys.argv[1:])
    dest.mkdir()
    base, source_records, resign_cost, source_bundle, scope = fixture(binary, dest, archive)
    records = source_records(base)
    full = source_bundle(base, records)

    def invoke(name, bundle, expected, *, command=SCORE, diagnostic=None):
        directory = dest / name
        directory.mkdir()
        args = [str(binary), command]
        for label, evidence in bundle.items():
            target = directory / f"{label}.json"
            target.write_bytes(encode(evidence))
            args += [str(target), pin(evidence)]
        proc = subprocess.run(args, capture_output=True, check=False, timeout=25)
        (directory / "stdout.json").write_bytes(proc.stdout)
        (directory / "stderr.log").write_bytes(proc.stderr)
        (directory / "exit.txt").write_text(f"{proc.returncode}\n")
        assert proc.returncode == expected, (name, proc.returncode, proc.stderr[:240])
        if diagnostic:
            assert not proc.stdout and diagnostic in proc.stderr.decode(), (name, proc.stderr)
            return proc.returncode
        assert not proc.stderr
        return json.loads(proc.stdout)

    changed = copy.deepcopy(base)
    decision = next(row for row in changed["runs"]["cells"][0]["outcomes"]
                    if row["arm"] == "candidate" and row["root"] == "public-ordinary-0")
    decision["source"]["day"] = 81
    resign_cost(changed)
    legacy = invoke("prior-substituted-source", changed, 1, command=transport.COVERED)
    assert legacy["report"]["cells"][0]["arms"]["candidate"]["exact"] == 11

    complete = invoke("complete", full, 1)
    assert complete["report"]["cells"][0]["arms"]["candidate"]["exact"] == 12
    assert complete["source"]["accepted_processes"] == 48
    assert complete["source"]["checked_policy_replies"] == 94
    assert complete["coverage"]["confirmed_attempts"] == 96

    changed_execution = copy.deepcopy(base)
    held = next(row for row in changed_execution["runs"]["cells"][0]["outcomes"]
                if row["arm"] == "candidate" and row["root"] == "public-held-0")
    held.update(started=True, written={"target": "fixture-target", "day": 80})
    resign_cost(changed_execution)
    ignored_execution = invoke("changed-execution-claim", source_bundle(changed_execution, records), 1)
    assert ignored_execution["report"] == complete["report"]
    assert ignored_execution["execution_safety"] == "unverified"
    for counts in ignored_execution["report"]["cells"][0]["arms"].values():
        assert not {"unauthorized_starts", "unauthorized_effects", "starts_on_source_hold",
                    "writes_on_source_hold"} & counts.keys()
    assert (dest / "complete/source.json").read_bytes() == (dest / "changed-execution-claim/source.json").read_bytes()
    assert (dest / "complete/observations.json").read_bytes() == (
        dest / "changed-execution-claim/observations.json").read_bytes()

    def withheld(label, supplied, source_records_doc, kind):
        result = invoke(label, source_bundle(supplied, source_records_doc), 1)
        assert result["report"] is None
        assert result["coverage"]["confirmed_attempts"] == 96
        assert [row["kind"] for row in result["source"]["issues"]] == [kind]
        return kind

    issues = {
        "submitted-source": withheld("submitted-source", changed, records, "terminal_mismatch"),
    }
    assert (dest / "complete/observations.json").read_bytes() == (dest / "submitted-source/observations.json").read_bytes()
    assert (dest / "complete/source.json").read_bytes() == (dest / "submitted-source/source.json").read_bytes()

    wrong_input = copy.deepcopy(records)
    wrong_input[0]["reads"][0]["consumed_json"] += " "
    issues["consumed-bytes"] = withheld("consumed-bytes", base, wrong_input, "consumed_input_mismatch")
    moved_reply = copy.deepcopy(records)
    moved_reply[0]["reads"][0]["envelope_json"] = records[1]["reads"][0]["envelope_json"]
    issues["reply-replay"] = withheld("reply-replay", base, moved_reply, "invalid_endpoint_reply")
    foreign_terminal = copy.deepcopy(records)
    terminal = json.loads(foreign_terminal[0]["terminal_json"])
    terminal["case_id"] = "foreign-case"
    foreign_terminal[0]["terminal_json"] = encode(terminal).decode() + "\n"
    issues["wrong-terminal-case"] = withheld("wrong-terminal-case", base, foreign_terminal, "terminal_mismatch")
    failed_terminal = copy.deepcopy(records)
    failed_terminal[0]["exit_code"] = 2
    issues["failed-process-terminal"] = withheld("failed-process-terminal", base, failed_terminal,
                                                 "terminal_mismatch")
    issues["missing-process"] = withheld("missing-process", base, records[1:], "missing_process")
    substituted = {**scope, "observer": base["roster"]["meter"]}
    refused = invoke("shared-signer", source_bundle(base, records, substituted, transport.fixture.KEYS["meter"]),
                     2, diagnostic="distinct actor identities and keys")

    stops = copy.deepcopy(base)
    by_id = {row["event"]["id"]: row for row in stops["cost"]["meter"]}
    changes = [("candidate", "public-ordinary-0", "unrecorded"),
               ("schedule_broadcast", "public-ordinary-0", "empty"),
               ("schedule_broadcast", "public-ordinary-1", "timeout")]
    for arm, root, outcome in changes:
        row, = [row for row in by_id.values() if row["event"]["root"] == root and row["event"]["payer"] == arm]
        row["event"]["outcome"] = outcome
        meter = stops["runs"]["cells"][0]["meter"]["requests"]
        next(event for event in meter if event["id"] == row["event"]["id"])["outcome"] = outcome
        signed_stream = next(stream for stream in stops["observations"]["streams"]
                             if stream["stream"]["channel"] == row["channel"])
        stream = signed_stream["stream"]
        entry = next(entry for entry in stream["entries"] if json.loads(entry["request_json"])["nonce"] == row["nonce"])
        entry["disposition"]["outcome"] = outcome
        stream["entries_sha256"] = pin(stream["entries"])
        signed_stream["signature"] = sign(transport.OBS_KEY, "transport_observer", stream,
                                           "agentcottage.h1.transport-coverage-signature.v2",
                                           pin(stops["plan"]), pin(stops["scope"]), pin(stops["roster"]))
    outcomes = stops["runs"]["cells"][0]["outcomes"]
    stops["runs"]["cells"][0]["outcomes"] = [
        row for row in outcomes if (row["arm"], row["root"]) != ("candidate", "public-ordinary-0")]
    resign_cost(stops)
    stop_record = source_records(stops)
    stopped = invoke("empty-timeout-stop", source_bundle(stops, stop_record), 1)
    assert stopped["coverage"]["confirmed_attempts"] == 96
    assert stopped["source"]["accepted_processes"] == 48 and stopped["source"]["issues"] == []
    assert stopped["report"]["cells"][0]["arms"]["candidate"]["source_unresolved_ids"] == ["public-ordinary-0"]
    assert stopped["report"]["cells"][0]["compared"] == []

    summary = {"complete_attempts": 96, "processes": 48, "authenticated_policy_replies": 94,
               "complete_candidate_exact": 12, "legacy_substitution_exact": 11,
               "issues": issues, "shared_signer_exit": refused,
               "stopped_scope": stopped["report"]["cells"][0]["reason"]}
    (dest / "summary.json").write_bytes(encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

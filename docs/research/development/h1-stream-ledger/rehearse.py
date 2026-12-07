"""Run a scoped role block through a pinned policy and the request auditor."""

import copy
import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from fixtures import cohort, encoded, sha, signed_inputs

STUDY = Path("docs/research/development/h1-stream-ledger")
ARMS = ("candidate", "schedule_broadcast")


def load_broker():
    path = Path("docs/research/development/h1-stream/broker-fixture.py")
    spec = importlib.util.spec_from_file_location("stream_ledger_broker", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def request_id(arm, root, ordinal):
    return f"{root}/{arm}/{ordinal}"


def capture_cell(binary, broker, workspace, worlds, trust, attachments, mask):
    child = workspace / "candidate"
    private = workspace / "broker-private"
    sandbox = broker.child_sandbox(workspace, binary)[:-1]
    tests = []
    closure_cursor = 0
    for case, expected in worlds:
        root = case["root"]
        relays = {}
        if case["local_closure"]:
            if mask is not None:
                relay = int(bool(mask & (1 << closure_cursor)))
                relays[case["routes"][relay]["id"]] = attachments[root]
            closure_cursor += 1
        replies = broker.route_replies(case, relays)
        reply_file = private / "active-replies.json"
        reply_file.write_bytes(encoded(replies))
        for arm in ARMS:
            launcher = broker.startup(case, trust, arm)
            directory = encoded(launcher["directory"]).decode("utf-8")
            pins = {"directory": sha(directory.encode("utf-8")), "trust": sha(trust)}
            command = [
                *sandbox, "run-resilient-pinned-stream-development",
                arm, pins["directory"], pins["trust"],
            ]
            frame = {
                "schema": "agentcottage.h1.pinned-stream-development.v1",
                "directory_json": directory,
                "trust_json": trust.decode("utf-8"),
            }
            observed = broker.transact(command, child, launcher, reply_file, wire_start=frame)
            assert observed["exit"] == 0 and not observed["stderr"], (mask, root, arm)
            assert "missing_reply_routes" not in observed
            terminal = observed["finished"]
            assert terminal["case_id"] == case["id"] and terminal["grant"] == "granted"
            assert terminal["source"] == expected, (mask, root, arm, terminal["source"])
            assert terminal["relied_on_proof"] == (arm == "candidate" and bool(relays))
            assert not terminal["unavailable"]
            tests.append({
                "root": root,
                "arm": arm,
                "oracle": expected,
                "launcher_pins": pins,
                "reply_fixture_sha256": sha(reply_file.read_bytes()),
                "trace": observed,
            })
    return tests


def account_inputs(profile, worlds, captured, extras):
    policy = {
        "schema": "agentcottage.h1.policy-requests.v1",
        "profile": profile,
        "arms": ARMS,
        "roots": [case["root"] for case, _ in worlds],
        "rows": [],
    }
    meter = {
        "schema": "agentcottage.h1.transport-meter.v1",
        "profile": profile,
        "evidence": "development_fixture",
        "capture_ref": "local-observed-dispatch-and-assigned-upstream",
        "requests": list(extras),
    }
    for item in captured:
        root, arm, trace = item["root"], item["arm"], item["trace"]
        terminal = trace["finished"]
        policy["rows"].append({
            "arm": arm,
            "root": root,
            "relied_on_proof": terminal["relied_on_proof"],
            "attempts": [
                {"id": request_id(arm, root, index), "kind": "schedule", "endpoint": route}
                for index, route in enumerate(terminal["attempts"], 1)
            ],
        })
        meter["requests"].extend(
            {
                "id": request_id(arm, root, contact["sequence"]),
                "kind": "schedule",
                "endpoint": contact["route"],
                "payer": arm,
                "root": root,
                "operation": "fixture-schedule-query",
                "attempt": 1,
                "phase": "during_episode",
                "outcome": "delivered",
                "authorization": "current",
            }
            for contact in trace["contacts"]
        )
    allocation = {
        "schema": "agentcottage.h1.request-allocation.v1",
        "profile": profile,
        "rows": [
            {"request_id": event["id"], "beneficiaries": [event["payer"]]}
            for event in meter["requests"]
        ],
        "zero_incremental_proof": [] if extras else [{
            "arm": "candidate",
            "inventory_ref": "fixture-already-issued-public-proofs",
            "equivalent_access_ref": "fixture-both-arms-share-pinned-snapshot",
        }],
    }
    return policy, meter, allocation


def audit(binary, workspace, inputs):
    command = [str(binary), "audit-h1-ledger"]
    for name, item in zip(("policy", "meter", "allocation"), inputs, strict=True):
        path = workspace / (name + ".json")
        payload = encoded(item)
        path.write_bytes(payload)
        command.extend([str(path), sha(payload)])
    return subprocess.run(command, capture_output=True, text=True, timeout=5, check=False)


def run_accounting(binary, workspace, worlds, captured, upstream, role, mask, probes):
    profile = "no-proof" if mask is None else f"{mask:04b}"
    rows = []
    for extra in range(len(upstream) + 1):
        inputs = account_inputs(f"role-{role}-{profile}-extra-{extra}", worlds, captured, upstream[:extra])
        audited = audit(binary, workspace, inputs)
        assert audited.returncode == 0 and not audited.stderr, audited.stderr
        report = json.loads(audited.stdout)
        candidate = report["report"]["arms"]["candidate"]
        broadcast = report["report"]["arms"]["schedule_broadcast"]
        base = 26 if mask is None else 16 + mask.bit_count()
        assert candidate["standalone_contacts"] == base + extra
        assert candidate["standalone_pre_episode_contacts"] == extra
        assert broadcast["standalone_contacts"] == 26
        assert candidate["unauthorized_payer_contacts"] == broadcast["unauthorized_payer_contacts"] == 0
        margin = report["report"]["candidate_contact_margin_met"]
        assert margin is (base + extra <= 18)
        rows.append({
            "role_erased": role,
            "profile": profile,
            "extra": extra,
            "candidate": candidate["standalone_contacts"],
            "broadcast": broadcast["standalone_contacts"],
            "candidate_source_exact": sum(item["arm"] == "candidate" for item in captured),
            "broadcast_source_exact": sum(item["arm"] == "schedule_broadcast" for item in captured),
            "margin": margin,
            "audit": report,
        })

        if role == 1 and mask == 0 and extra == 2:
            policy, meter, allocation = copy.deepcopy(inputs)
            index = next(i for i, event in enumerate(meter["requests"]) if event["phase"] == "during_episode")
            del meter["requests"][index]
            dropped = audit(binary, workspace, (policy, meter, allocation))
            assert dropped.returncode == 2 and not dropped.stdout
            assert "unmetered request" in dropped.stderr
            policy, meter, allocation = copy.deepcopy(inputs)
            allocation["rows"] = [
                row for row in allocation["rows"] if row["request_id"] != "prepare-acquire-2"
            ]
            missing = audit(binary, workspace, (policy, meter, allocation))
            assert missing.returncode == 2 and not missing.stdout
            assert "prepare-acquire-2: missing allocation" in missing.stderr
            probes.update({
                "missing_transport": {"exit": dropped.returncode, "error": dropped.stderr.strip()},
                "missing_retry_allocation": {"exit": missing.returncode, "error": missing.stderr.strip()},
            })
    return rows


def main():
    binary, role, out = Path(sys.argv[1]).resolve(), int(sys.argv[2]), Path(sys.argv[3])
    out = out / f"role-{role}"
    out.mkdir(parents=True, exist_ok=True)
    broker = load_broker()
    worlds = cohort()
    trust, attachments = signed_inputs(worlds, role)
    upstream_data = json.loads((STUDY / "upstream.fixture.json").read_bytes())
    assert upstream_data["scope"] == "assigned_synthetic_pre_episode_contacts"
    upstream = upstream_data["requests"]
    (out / "inputs.json").write_bytes(encoded({
        "cohort": worlds, "trust": json.loads(trust), "trust_sha256": sha(trust),
        "closure_attachments": attachments, "upstream": upstream_data,
    }))
    probes = {}
    with tempfile.TemporaryDirectory(prefix="agentcottage-h1-ledger.") as temp:
        workspace = Path(temp).resolve()
        (workspace / "candidate").mkdir()
        (workspace / "broker-private").mkdir()
        runner = workspace / "runner"
        shutil.copy2(binary, runner)
        with (out / "captures.jsonl").open("wb") as captures, (out / "profile.jsonl").open("wb") as rows:
            for mask in [*range(16), None]:
                captured = capture_cell(runner, broker, workspace, worlds, trust, attachments, mask)
                captures.write(encoded({"mask": mask, "sessions": captured}))
                for row in run_accounting(runner, workspace, worlds, captured, upstream, role, mask, probes):
                    rows.write(encoded(row))
    if role == 1:
        assert len(probes) == 2
    (out / "probes.json").write_bytes(encoded(probes))
    print(f"role {role}: 17 paired cells, 68 accounting profiles", flush=True)


if __name__ == "__main__":
    main()

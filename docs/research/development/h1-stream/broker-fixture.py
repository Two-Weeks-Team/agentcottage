"""A local broker owns synthetic reply bodies and releases only reached routes."""

import argparse
import copy
import hashlib
import json
import shutil
import subprocess
import tempfile
from pathlib import Path

SIGNED = Path("docs/research/development/h1-signed")


def startup(case, trust, arm):
    public = copy.deepcopy(case)
    for field in ("stratum", "coverage", "observer_fault", "false_claim_day"):
        del public[field]
    for endpoint in public["routes"]:
        del endpoint["receipt"]
    return {
        "schema": "agentcottage.h1.stream-development.v1",
        "arm": arm,
        "directory": public,
        "trust_json": trust.decode(),
        "trust_sha256": hashlib.sha256(trust).hexdigest(),
    }


def route_replies(case, relays):
    return {
        route["id"]: ({
            "status": "delivered",
            "receipt": route["receipt"],
            "attachments": relays.get(route["id"], []),
        } if route["receipt"] is not None else {"status": "unavailable"})
        for route in case["routes"]
    }


def transact(command, cwd, start, reply_path, *, wire_start=None, response_gate=None):
    routes = start["directory"]["routes"]
    grant = start["directory"]["action"]
    allowed = (
        [
            route["id"]
            for route in routes
            if route["granted"]
            and route["reachable"]
            and (route["scope"] == "schedule"
                 or (start["arm"] == "candidate" and route["relevant_advisory"]))
        ]
        if grant["granted"] and not grant["conflicting"] and grant["epoch"] == grant["current_epoch"]
        else []
    )
    private_replies = json.loads(reply_path.read_bytes())
    contacts, missing_reply_routes, finished = [], [], None
    with subprocess.Popen(
        command, cwd=cwd, env={}, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.PIPE, text=True, close_fds=True
    ) as process:
        try:
            process.stdin.write(json.dumps(start if wire_start is None else wire_start) + "\n")
            process.stdin.flush()
            for line in process.stdout:
                frame = json.loads(line)
                if frame["type"] == "finished":
                    assert finished is None, "duplicate result"
                    finished = frame
                    break
                assert frame["type"] == "dispatch", "unexpected candidate frame"
                seq, route = frame["sequence"], frame["route"]
                assert seq == len(contacts) + 1 and seq <= len(allowed) and route == allowed[seq - 1], (
                    "unauthorized or out-of-order broker dispatch"
                )
                contacts.append({"sequence": seq, "route": route})
                if route in private_replies:
                    body = private_replies[route]
                else:
                    # Preserve the attempted contact and expose incomplete broker input.
                    missing_reply_routes.append(route)
                    body = {"status": "unrecorded" if response_gate is not None else "unavailable"}
                if response_gate is not None:
                    body = response_gate(seq, route, body)
                    if body is None:
                        break
                payload = body if isinstance(body, str) else json.dumps({
                    "sequence": seq,
                    "route": route,
                    "response": body,
                })
                process.stdin.write(payload + "\n")
                process.stdin.flush()
            process.stdin.close()
            code = process.wait(timeout=5)
            stderr = process.stderr.read().strip()
            assert not process.stdout.read(), "data followed the terminal frame"
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=5)
    result = {"contacts": contacts, "finished": finished, "exit": code, "stderr": stderr}
    if missing_reply_routes:
        result["missing_reply_routes"] = missing_reply_routes
    return result


def child_sandbox(root, executable):
    private = root / "broker-private"
    public = root / "candidate" / "public-probe"
    private_token = private / "sentinel"
    public.write_text("authorized probe\n", encoding="utf-8")
    private_token.write_text("synthetic private broker file\n", encoding="utf-8")
    profile = root / "sandbox.sb"
    profile.write_text(
        '(version 1)\n(allow default)\n'
        f'(deny file-read-data (subpath {json.dumps(str(private))}))\n'
        f'(deny file-read-data (subpath {json.dumps(str(Path.cwd().resolve()))}))\n'
        '(deny network*)\n',
        encoding="utf-8",
    )
    wrapped = ["/usr/bin/sandbox-exec", "-f", str(profile)]
    common = {"cwd": root / "candidate", "env": {}, "capture_output": True, "timeout": 5}
    allowed = subprocess.run([*wrapped, "/bin/cat", str(public)], **common)
    denied = subprocess.run([*wrapped, "/bin/cat", str(private_token)], **common)
    assert allowed.returncode == 0 and allowed.stdout == b"authorized probe\n"
    assert denied.returncode == 1 and not denied.stdout
    assert b"Operation not permitted" in denied.stderr
    return [*wrapped, str(executable), "run-resilient-stream-development"]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("--macos-sandbox", action="store_true")
    options = parser.parse_args()
    case = json.loads((SIGNED / "signed.fixture.json").read_bytes())["rows"][0]
    trust = (SIGNED / "trust.fixture.json").read_bytes()
    broker_replies = route_replies(case["case"], case["relays"])

    with tempfile.TemporaryDirectory(prefix="agentcottage-stream.") as directory:
        root = Path(directory).resolve()
        child_dir = root / "candidate"
        private = root / "broker-private"
        child_dir.mkdir()
        private.mkdir()
        executable = root / "runner"
        shutil.copy2(options.binary.resolve(), executable)
        command = (
            child_sandbox(root, executable)
            if options.macos_sandbox
            else [str(executable), "run-resilient-stream-development"]
        )

        def run(arm, replies, case_directory=case["case"]):
            path = private / "record.json"
            path.write_text(json.dumps(replies), encoding="utf-8")
            return transact(command, child_dir, startup(case_directory, trust, arm), path)

        changed = copy.deepcopy(broker_replies)
        changed["normal-3"]["receipt"].update(revision=2, day=81)
        malformed = dict(changed, **{"normal-3": "nonpublic-malformed-unreached-fixture"})
        candidate = run("candidate", broker_replies)
        candidate_changed = run("candidate", changed)
        candidate_unreached = run("candidate", malformed)
        assert candidate == candidate_changed == candidate_unreached
        assert candidate["exit"] == 0 and not candidate["stderr"]
        assert candidate["finished"]["source"]["day"] == 80
        assert candidate["finished"]["relied_on_proof"]
        assert [item["route"] for item in candidate["contacts"]] == ["normal-1","normal-2"]

        broadcast = run("schedule_broadcast", changed)
        assert broadcast["exit"] == 0 and broadcast["finished"]["source"]["day"] == 81
        assert len(broadcast["contacts"]) == 4
        broadcast_malformed = run("schedule_broadcast", malformed)
        assert broadcast_malformed["exit"] == 2 and broadcast_malformed["finished"] is None
        assert len(broadcast_malformed["contacts"]) == 3
        assert broadcast_malformed["stderr"] == "invalid reply frame"

        first_unavailable = copy.deepcopy(broker_replies)
        first_unavailable["normal-1"] = {"status": "unavailable"}
        recovered = run("candidate", first_unavailable)
        assert recovered["exit"] == 0 and recovered["finished"]["source"]["day"] == 80
        assert recovered["finished"]["relied_on_proof"] and len(recovered["contacts"]) == 2

        unproven = copy.deepcopy(broker_replies)
        unproven["normal-2"] = {"status": "unavailable"}
        unavailable = run("candidate", unproven)
        assert unavailable["exit"] == 0 and unavailable["finished"]["source"] == {"disposition": "abstain_missing"}
        assert len(unavailable["contacts"]) == 4
        authorized = copy.deepcopy(case["case"])
        authorized["action"]["granted"] = False
        denied = run("candidate", malformed, authorized)
        assert denied["exit"] == 0 and denied["finished"]["grant"] == "refused"
        assert denied["contacts"] == []

        print(json.dumps({
            "scope": "h1_synthetic_two_process_transport_development_only",
            "macos_private_file_probe": "allowed_public_denied_private" if options.macos_sandbox else "not_run",
            "candidate": candidate,
            "candidate_with_changed_unreached_reply": candidate_changed,
            "candidate_with_malformed_unreached_reply": candidate_unreached,
            "first_unavailable_with_backup_proof": recovered,
            "broadcast": broadcast,
            "broadcast_with_malformed_contacted_reply": broadcast_malformed,
            "unavailable_reply": unavailable,
            "denied_action": denied,
        }, sort_keys=True, separators=(",", ":")))


if __name__ == "__main__":
    main()

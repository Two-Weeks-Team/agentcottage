"""Join two actual pinned Rust inquiry subprocesses to the public source gate."""

import copy
import json
import subprocess
import sys
from pathlib import Path

from replay import SCORE, digest, encode, fixture, pin, sign, transport


ROOT = "public-ordinary-0"
ARMS = ("candidate", "schedule_broadcast")


def bind_directory(bundle, directory):
    directory_pin = pin(directory)
    assignments = bundle["cost"]["assignments"]
    target = {row["run"]: row for row in assignments if row["root"] == ROOT}
    for assignment in target.values():
        assignment["directory_sha256"] = directory_pin
    raw_by_nonce = {}
    meter = {row["event"]["id"]: row for row in bundle["cost"]["meter"]}
    for launch in bundle["cost"]["launches"]:
        if launch["run"] in target:
            request = json.loads(launch["request_json"])
            request["scope_sha256"] = directory_pin
            launch["request_json"] = encode(request).decode()
            meter[launch["id"]]["request_sha256"] = pin(request)
            raw_by_nonce[request["nonce"]] = launch["request_json"]
    for signed_stream in bundle["observations"]["streams"]:
        stream = signed_stream["stream"]
        for entry in stream["entries"]:
            nonce = json.loads(entry["request_json"])["nonce"]
            if nonce in raw_by_nonce:
                entry["request_json"] = raw_by_nonce[nonce]
        stream["entries_sha256"] = pin(stream["entries"])
        signed_stream["signature"] = sign(
            transport.OBS_KEY, "transport_observer", stream,
            "agentcottage.h1.transport-coverage-signature.v2",
            pin(bundle["plan"]), pin(bundle["scope"]), pin(bundle["roster"]),
        )


def process(binary, arm, directory, trust, record, folder):
    folder.mkdir()
    startup = encode({"schema": "agentcottage.h1.pinned-stream-development.v1",
                      "directory_json": encode(directory).decode(), "trust_json": trust.decode()}) + b"\n"
    argv = [str(binary), "run-resilient-pinned-stream-development", arm, pin(directory), digest(trust)]
    with subprocess.Popen(argv, cwd=folder, env={}, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as child:
        try:
            child.stdin.write(startup)
            child.stdin.flush()
            dispatch_bytes = child.stdout.readline()
            dispatch = json.loads(dispatch_bytes)
            route = directory["routes"][0]["id"]
            assert dispatch == {"type": "dispatch", "sequence": 1, "route": route}
            read, = record["reads"]
            response = json.loads(read["consumed_json"])
            assert response["outcome"] == "delivered" and not response["stop"]
            projected = encode({"sequence": 1, "route": route, "response": response["route_reply"]}) + b"\n"
            terminal_bytes, stderr = child.communicate(input=projected, timeout=5)
        finally:
            if child.poll() is None:
                child.kill()
                child.wait(timeout=5)
    terminal = json.loads(terminal_bytes)
    assert child.returncode == 0 and not stderr
    assert terminal["case_id"] == ROOT and terminal["attempts"] == [route]
    assert terminal["source"] == {"disposition": "select", "day": 80}
    files = {"startup.json": startup, "dispatch.json": dispatch_bytes,
             "adapter-input.json": read["consumed_json"].encode(), "policy-input.json": projected,
             "terminal.json": terminal_bytes, "stderr.log": stderr}
    for name, data in files.items():
        (folder / name).write_bytes(data)
    record.update(interface="modern_stream", startup_json=startup.decode(),
                  terminal_json=terminal_bytes.decode(), exit_code=child.returncode, stderr=stderr.decode())
    read["child_input_json"] = projected.decode()
    return {"arm": arm, "run": record["run"], "exit": child.returncode,
            "digests": {name: digest(data) for name, data in files.items()}}


def main():
    binary, dest, archive = (Path(arg).resolve() for arg in sys.argv[1:])
    dest.mkdir()
    directory = {
        "id": ROOT, "root": "public-source-live-process", "target": "fixture-target", "tick": 10,
        "action": {"granted": True, "epoch": 4, "current_epoch": 4, "conflicting": False},
        "local_closure": False, "local": None, "registry_granted": False,
        "routes": [{"id": "ordinary-0-route-0", "scope": "schedule", "granted": True,
                    "reachable": True, "relevant_advisory": False}],
    }
    trust = Path("docs/research/development/h1-signed/trust.fixture.json").read_bytes()
    bundle, source_records, resign_cost, source_bundle, scope = fixture(binary, dest, archive)
    bind_directory(bundle, directory)
    scope["assignments_sha256"] = pin(bundle["cost"]["assignments"])
    resign_cost(bundle)
    records = source_records(bundle)
    recorded = []
    for arm in ARMS:
        assignment, = [row for row in bundle["cost"]["assignments"] if row["root"] == ROOT and row["arm"] == arm]
        record, = [row for row in records if row["run"] == assignment["run"]]
        recorded.append(process(binary, arm, directory, trust, record, dest / arm))

    def admit(name, processes):
        evidence_dir = dest / name
        evidence_dir.mkdir()
        argv = [str(binary), SCORE]
        for label, value in source_bundle(bundle, processes).items():
            output = evidence_dir / f"{label}.json"
            output.write_bytes(encode(value))
            argv += [str(output), pin(value)]
        admitted = subprocess.run(argv, capture_output=True, timeout=20, check=False)
        assert admitted.returncode == 1 and not admitted.stderr, admitted.stderr
        (evidence_dir / "score.json").write_bytes(admitted.stdout)
        (evidence_dir / "exit.txt").write_text(f"{admitted.returncode}\n")
        return json.loads(admitted.stdout)

    report = admit("evidence", records)
    assert report["source"]["accepted_processes"] == 48 and not report["source"]["issues"]
    assert report["source"]["checked_modern_processes"] == 2
    assert report["report"]["cells"][0]["arms"]["candidate"]["exact"] == 12
    changed = copy.deepcopy(records)
    changed_process = next(row for row in changed if row["run"] == recorded[0]["run"])
    read, = changed_process["reads"]
    projected = json.loads(read["child_input_json"])
    projected["response"]["receipt"]["day"] = 81
    read["child_input_json"] = encode(projected).decode() + "\n"
    rejected = admit("altered-child-input", changed)
    assert rejected["report"] is None and rejected["coverage"]["confirmed_attempts"] == 96
    assert [row["kind"] for row in rejected["source"]["issues"]] == ["child_input_mismatch"]
    untrusted = copy.deepcopy(records)
    process_record = next(row for row in untrusted if row["run"] == recorded[0]["run"])
    startup = json.loads(process_record["startup_json"])
    startup["trust_json"] = "{}"
    process_record["startup_json"] = encode(startup).decode() + "\n"
    malformed = admit("malformed-child-trust", untrusted)
    assert malformed["report"] is None and malformed["coverage"]["confirmed_attempts"] == 96
    assert [row["kind"] for row in malformed["source"]["issues"]] == ["startup_mismatch"]
    (dest / "summary.json").write_bytes(encode({
        "scope": "two captured disposable Rust subprocesses and 46 generated companion transcripts",
        "processes": recorded, "admitted_processes": report["source"]["accepted_processes"],
        "attempts": report["coverage"]["confirmed_attempts"], "altered_child_input_score": False,
        "malformed_child_trust_score": False,
    }) + b"\n")


if __name__ == "__main__":
    main()

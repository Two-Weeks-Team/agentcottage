"""Independent PR #15 review probes using only the archived synthetic signing fixture."""

import argparse
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import select
import subprocess


def startup(archive):
    fixture = archive / "docs/research/development/h1-signed"
    row = json.loads((fixture / "signed.fixture.json").read_bytes())["rows"][0]
    trust = (fixture / "trust.fixture.json").read_bytes()
    case = row["case"]
    directory = {key: case[key] for key in (
        "id", "root", "target", "tick", "action", "local_closure", "local", "registry_granted"
    )}
    directory["routes"] = [
        {key: route[key] for key in ("id", "scope", "granted", "reachable", "relevant_advisory")}
        for route in case["routes"]
    ]
    start = {
        "schema": "agentcottage.h1.stream-development.v1", "arm": "candidate",
        "directory": directory, "trust_json": trust.decode(),
        "trust_sha256": hashlib.sha256(trust).hexdigest(),
    }
    bodies = {
        route["id"]: {"status": "delivered", "receipt": route["receipt"],
                      "attachments": row["relays"].get(route["id"], [])}
        for route in case["routes"]
    }
    return start, bodies


def run(binary, start, bodies, *, wrong=None):
    frames = []
    with subprocess.Popen(
        [binary, "run-resilient-stream-development"], stdin=subprocess.PIPE,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0, env={}, close_fds=True
    ) as child:
        try:
            def send(frame):
                body = frame if isinstance(frame, bytes) else json.dumps(frame).encode()
                child.stdin.write(body + b"\n")

            send(start)
            while True:
                # The broker withholds each reply until it has read the corresponding dispatch.
                assert select.select([child.stdout], [], [], 3)[0], "child withheld output"
                line = child.stdout.readline()
                if not line:
                    break
                frame = json.loads(line)
                frames.append(frame)
                if frame["type"] == "finished":
                    break
                assert frame["type"] == "dispatch" and frame["sequence"] == len(frames), frames
                if wrong == "eof":
                    child.stdin.close()
                    continue
                body = bodies[frame["route"]]
                if isinstance(body, bytes):
                    send(body)
                    continue
                reply = {"sequence": frame["sequence"], "route": frame["route"], "response": body}
                if wrong is not None:
                    key, value = wrong
                    reply[key] = value
                send(reply)
            if not child.stdin.closed:
                child.stdin.close()
            code = child.wait(timeout=3)
            assert not child.stdout.read(), "data after finished"
            return {"exit": code, "frames": frames, "stderr": child.stderr.read().decode().strip()}
        finally:
            if child.poll() is None:
                child.kill()


def assert_error(result, stderr, pending=()):
    assert result["exit"] == 2 and result["stderr"] == stderr, result
    assert [frame["route"] for frame in result["frames"]] == list(pending), result


def final(result):
    assert result["exit"] == 0 and not result["stderr"], result
    frame = result["frames"][-1]
    assert frame["type"] == "finished", result
    assert {"effect", "observation", "started", "confirmation"}.isdisjoint(frame), result
    assert frame["attempts"] == [prior["route"] for prior in result["frames"][:-1]], result
    return frame


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("archive", type=Path)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    start, bodies = startup(args.archive)
    capture = {}

    def record(name, initial, replies, **kwargs):
        capture[name] = run(args.binary.resolve(), initial, replies, **kwargs)
        return capture[name]

    positive = record("flush_before_matching_replies", start, bodies)
    assert final(positive)["attempts"] == ["normal-1", "normal-2"]
    assert final(positive)["source"] == {"disposition": "select", "day": 80}

    for field in ["observer_fault", "false_claim_day", "coverage"]:
        bad_start = deepcopy(start)
        bad_start["directory"][field] = "synthetic-reply-only-marker"
        assert_error(record(f"startup_rejects_{field}", bad_start, bodies), "invalid start frame")
    bad_start = deepcopy(start)
    bad_start["directory"]["routes"][2]["receipt"] = bodies["normal-3"]["receipt"]
    assert_error(record("startup_rejects_route_receipt", bad_start, bodies), "invalid start frame")
    for key, value in [("route", "normal-2"), ("sequence", 2)]:
        bad = record(f"wrong_{key}", start, bodies, wrong=(key, value))
        assert_error(bad, "reply does not match the pending dispatch", ["normal-1"])
    assert_error(record("missing_reply_eof", start, bodies, wrong="eof"),
                 "missing reply frame", ["normal-1"])

    malformed = {**bodies, "normal-3": b"unreleased synthetic malformed line"}
    assert record("malformed_unreached_candidate", start, malformed) == positive
    broadcast = {**start, "arm": "schedule_broadcast"}
    assert_error(record("malformed_reached_broadcast", broadcast, malformed), "invalid reply frame",
                 ["normal-1", "normal-2", "normal-3"])
    changed = deepcopy(bodies)
    changed["normal-3"]["receipt"].update(revision=2, day=81)
    assert record("changed_unreached_candidate", start, changed) == positive
    assert final(record("changed_reached_broadcast", broadcast, changed))["source"]["day"] == 81

    denied = deepcopy(start)
    denied["directory"]["action"]["granted"] = False
    denied_final = final(record("grant_denied", denied, malformed))
    assert denied_final["grant"] == "refused" and denied_final["attempts"] == []

    empty = {**bodies, "normal-2": {"status": "delivered", "receipt": None, "attachments": []}}
    explicit = record("explicit_empty", start, empty)
    assert len(final(explicit)["attempts"]) == 4 and final(explicit)["source"]["day"] == 80
    unavailable = {**bodies, "normal-2": {"status": "unavailable"}}
    withheld = final(record("unavailable_without_proof", start, unavailable))
    assert withheld["source"] == {"disposition": "abstain_missing"}
    assert withheld["unavailable"] == ["normal-2"] and len(withheld["attempts"]) == 4
    omitted = {**bodies, "normal-2": {"status": "delivered", "attachments": []}}
    # Preserve the observed ambiguity at this head as a development finding.
    assert record("omitted_receipt_field", start, omitted) == explicit

    unreachable = deepcopy(broadcast)
    unreachable["directory"]["routes"][2]["reachable"] = False
    filtered = final(record("startup_route_filtered", unreachable, changed))
    assert filtered["source"]["day"] == 80 and len(filtered["attempts"]) == 3
    assert filtered["unavailable"] == []

    print(json.dumps(capture, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

"""Sign public control frames and compare their Rust projection to the existing decoder."""

import copy
import hashlib
import json
import subprocess
import sys
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


SCOPE = "ab" * 32
KEYS = {name: Ed25519PrivateKey.from_private_bytes(bytes([number]) * 32)
        for number, name in enumerate(("route-owner", "registry-owner", "broker-observer"), 1)}


def encoded(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False).encode() + b"\n"


def pin(data):
    return hashlib.sha256(data).hexdigest()


def signer(name):
    return {"actor_ref": name, "public_key_hex": KEYS[name].public_key().public_bytes_raw().hex()}


def main():
    binary, output = (Path(value).resolve() for value in sys.argv[1:])
    output.mkdir(parents=True)
    roster = {"schema": "agentcottage.broker-roster-development.v1",
              "endpoints": [{"channel": channel, "endpoint": channel + "-endpoint", "signer": signer(channel + "-owner")}
                            for channel in ("route", "registry")],
              "observer": signer("broker-observer")}

    def request(channel):
        return {"schema": "agentcottage.broker-request-development.v1", "scope_sha256": SCOPE,
                "sequence": 1, "channel": channel, "endpoint": channel + "-endpoint", "nonce": "91" * 32}

    def frame(dispatch, value):
        return encoded({"schema": "agentcottage.broker-response-development.v1",
                        "scope_sha256": dispatch["scope_sha256"], "sequence": dispatch["sequence"],
                        "endpoint": dispatch["endpoint"], "reply": value})

    def exercise(name, dispatch, reply, key, *, expected_exit=0, expected_outcome=None,
                 roster_doc=roster, signed_request=None, wrong_roster_pin=False, changed_reply=None):
        directory = output / name
        directory.mkdir()
        request_bytes = encoded(dispatch)
        roster_bytes = encoded(roster_doc)
        (directory / "request.json").write_bytes(request_bytes)
        (directory / "roster.json").write_bytes(roster_bytes)
        statement = encoded({"domain": "agentcottage.broker-reply-signature.v1",
                             "request_sha256": pin(encoded(signed_request) if signed_request else request_bytes),
                             "roster_sha256": pin(roster_bytes), "reply_sha256": pin(reply)})[:-1]
        envelope = encoded({"schema": "agentcottage.signed-broker-reply-development.v1",
                            "frame_json": (changed_reply or reply).decode(),
                            "signature_hex": KEYS[key].sign(statement).hex()})
        (directory / "input.json").write_bytes(envelope)
        result = subprocess.run([str(binary), "validate-signed-broker-response-development",
                                 str(directory / "request.json"), pin(request_bytes),
                                 str(directory / "roster.json"), "0" * 64 if wrong_roster_pin else pin(roster_bytes)],
                                input=envelope, capture_output=True, timeout=3, check=False)
        (directory / "stdout.json").write_bytes(result.stdout)
        (directory / "stderr.log").write_bytes(result.stderr)
        (directory / "exit.txt").write_text(f"{result.returncode}\n")
        assert result.returncode == expected_exit, (name, result.returncode, result.stderr)
        if expected_exit == 2:
            assert not result.stdout and expected_outcome in result.stderr.decode(), name
            return {"exit": 2, "reason": result.stderr.decode().strip()}
        value = json.loads(result.stdout)
        assert not result.stderr and value["outcome"] == expected_outcome, name
        if expected_outcome == "origin_rejected":
            assert value["registry_coverage"] is None and value["stop"] is False, name
        else:
            old = subprocess.run([str(binary), "validate-broker-response-development", str(dispatch["sequence"]),
                                  dispatch["channel"], dispatch["endpoint"], dispatch["channel"] + "-owner", SCOPE],
                                 input=reply, capture_output=True, timeout=3, check=False)
            assert old.returncode == 0 and old.stdout == result.stdout, name
        return {"exit": 0, "projection": value}

    route = request("route")
    registry = request("registry")
    receipt = {"status": "delivered_route", "origin_ref": "route-owner", "attachments": [],
               "receipt": {"owner": "schedule", "revision": 2, "day": 81, "from": 1, "until": 20}}
    route_reply = frame(route, receipt)
    claim = {"case_id": "different-root", "tick": 45, "revision": 7, "day": 90, "route_ids": ["z", "a"]}
    registry_reply = frame(registry, {"status": "delivered_registry", "origin_ref": "registry-owner",
                                     "claim_json": encoded(claim).decode()})
    timeout = frame(route, {"status": "timeout"})
    tests = {
        "signed-route": exercise("signed-route", route, route_reply, "route-owner", expected_outcome="delivered"),
        "signed-registry": exercise("signed-registry", registry, registry_reply, "registry-owner", expected_outcome="delivered"),
        "signed-empty": exercise("signed-empty", route, frame(route, {"status": "empty", "origin_ref": "route-owner"}),
                                 "route-owner", expected_outcome="empty"),
        "signed-timeout": exercise("signed-timeout", route, timeout, "broker-observer", expected_outcome="timeout"),
        "signed-gap": exercise("signed-gap", route, frame(route, {"status": "unrecorded"}), "broker-observer", expected_outcome="unrecorded"),
        "registry-foreign-key": exercise("registry-foreign-key", registry, registry_reply, "route-owner", expected_outcome="origin_rejected"),
    }
    assert tests["signed-registry"]["projection"]["registry_coverage"] == claim
    assert tests["signed-gap"]["projection"]["stop"]
    alias = copy.deepcopy(roster)
    alias["observer"]["public_key_hex"] = signer("route-owner")["public_key_hex"]
    cases = [
        ("foreign-origin-key", route, route_reply, "registry-owner", "signature failed", {}),
        ("changed-reply-bytes", route, route_reply, "route-owner", "signature failed",
         {"changed_reply": frame(route, receipt).replace(b'"day":81', b'"day":82')}),
        ("changed-nonce", {**route, "nonce": "92" * 32}, route_reply, "route-owner", "signature failed",
         {"signed_request": route}),
        ("alternate-channel", {**route, "channel": "registry"}, route_reply, "route-owner", "not enrolled", {}),
        ("foreign-scope", route, frame({**route, "scope_sha256": "cd" * 32}, receipt), "route-owner", "does not match its dispatch", {}),
        ("missing-endpoint", {**route, "endpoint": "unknown"}, route_reply, "route-owner", "not enrolled", {}),
        ("forged-timeout", route, timeout, "route-owner", "signature failed", {}),
        ("aliased-observer", route, route_reply, "route-owner", "distinct from the observer", {"roster_doc": alias}),
        ("foreign-roster-pin", route, route_reply, "route-owner", "pinned SHA-256", {"wrong_roster_pin": True}),
    ]
    for name, dispatch, reply, key, error, options in cases:
        tests[name] = exercise(name, dispatch, reply, key, expected_exit=2, expected_outcome=error, **options)
    (output / "summary.json").write_bytes(encoded(tests))


if __name__ == "__main__":
    main()

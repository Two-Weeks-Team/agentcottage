"""Exercise common frame limits and signature-only substitution refusals."""

import hashlib
import json
import subprocess
import sys
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


LIMIT = 1_048_576
SCOPE = "4c" * 32


def encode(value):
    return json.dumps(value, separators=(",", ":")).encode()


def pin(value):
    return hashlib.sha256(value).hexdigest()


def main():
    binary, out = (Path(arg).resolve() for arg in sys.argv[1:])
    out.mkdir(parents=True)
    key = Ed25519PrivateKey.from_private_bytes(b"a" * 32)
    observer = Ed25519PrivateKey.from_private_bytes(b"b" * 32)
    issuer = {"actor_ref": "joint-issuer", "public_key_hex": key.public_key().public_bytes_raw().hex()}
    roster = {"schema": "agentcottage.broker-roster-development.v1",
              "endpoints": [{"channel": channel, "endpoint": "overlap", "signer": issuer}
                            for channel in ("route", "registry")],
              "observer": {"actor_ref": "broker-observer",
                           "public_key_hex": observer.public_key().public_bytes_raw().hex()}}
    route = {"schema": "agentcottage.broker-request-development.v1", "scope_sha256": SCOPE,
             "sequence": 1, "endpoint": "overlap", "channel": "route", "nonce": "57" * 32}
    registry = {**route, "channel": "registry"}
    frame = encode({"schema": "agentcottage.broker-response-development.v1", "scope_sha256": SCOPE,
                    "sequence": 1, "endpoint": "overlap",
                    "reply": {"status": "empty", "origin_ref": "joint-issuer"}})
    roster_bytes = encode(roster)

    def run(name, reply, expected, *, request=route, enrolled=roster_bytes,
            sign_request=None, sign_roster=None, wrapper_padding=0, parallel=False):
        target = out / name
        target.mkdir()
        request_bytes = encode(request)
        request_path = target / "request.json"
        roster_path = target / "roster.json"
        request_path.write_bytes(request_bytes)
        roster_path.write_bytes(enrolled)
        message = encode({"domain": "agentcottage.broker-reply-signature.v1",
                          "request_sha256": pin(encode(sign_request) if sign_request else request_bytes),
                          "roster_sha256": pin(sign_roster or enrolled), "reply_sha256": pin(reply)})
        envelope = encode({"schema": "agentcottage.signed-broker-reply-development.v1",
                           "frame_json": reply.decode(), "signature_hex": key.sign(message).hex()})
        envelope += b" " * wrapper_padding + b"\n"
        result = subprocess.run([str(binary), "validate-signed-broker-response-development",
                                 str(request_path), pin(request_bytes), str(roster_path), pin(enrolled)],
                                input=envelope, capture_output=True, timeout=8, check=False)
        record = {"exit": result.returncode, "stdout": result.stdout.decode(), "stderr": result.stderr.decode(),
                  "frame_bytes": len(reply), "envelope_bytes": len(envelope), "envelope_sha256": pin(envelope)}
        if parallel:
            old = subprocess.run([str(binary), "validate-broker-response-development", "1", "route",
                                  "overlap", "joint-issuer", SCOPE], input=reply, capture_output=True,
                                 timeout=8, check=False)
            assert old.returncode == expected and old.stdout == result.stdout, name
        (target / "result.json").write_bytes(encode(record) + b"\n")
        assert result.returncode == expected, (name, record)
        if expected:
            assert not result.stdout, name
        return record

    at_limit = frame + b"\t" * (LIMIT - len(frame) - 1) + b"\n"
    good = run("at-limit", at_limit, 0, parallel=True)
    assert good["frame_bytes"] == LIMIT and good["envelope_bytes"] > LIMIT
    excess = run("over-limit", at_limit[:-1] + b"\t\n", 2, parallel=True)
    assert "frame length or delimiter" in excess["stderr"]
    wrapper = run("excess-wrapper", frame + b"\n", 2, wrapper_padding=6 * LIMIT + 512)
    assert "signed broker response frame length or delimiter" in wrapper["stderr"]
    repinned = run("repinned-roster", frame + b"\n", 2, enrolled=roster_bytes + b"\n", sign_roster=roster_bytes)
    assert "signature failed" in repinned["stderr"]
    changed_channel = run("reenrolled-channel", frame + b"\n", 0, request=registry, sign_request=route)
    assert json.loads(changed_channel["stdout"])["outcome"] == "origin_rejected"
    accepted_channel = run("registry-control", frame + b"\n", 0, request=registry)
    assert json.loads(accepted_channel["stdout"])["outcome"] == "empty"
    (out / "summary.json").write_bytes(encode({"at_limit":good, "over_limit":excess, "excess_wrapper":wrapper,
                                              "repinned_roster":repinned, "changed_channel":changed_channel,
                                              "registry_control":accepted_channel}) + b"\n")


if __name__ == "__main__":
    main()

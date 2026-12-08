"""Independently replay the exact retained fixture signatures with OpenSSH."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory


def digest(raw):
    return list(sha256(raw).digest())


def audit(path, expected):
    raw = path.read_bytes()
    assert sha256(raw).hexdigest() == expected
    capture = json.loads(raw)
    assert capture["scope"] == "local_m2_refusal_exchange_fixture"
    signers = capture["allowed_signers"].encode()
    keys = [line.split() for line in signers.splitlines()]
    assert [key[0] for key in keys] == [b"owner", b"executor", b"observer", b"successor"]
    assert all(len(key) == 3 and key[1] == b"ssh-ed25519" for key in keys)
    assert len({key[2] for key in keys}) == 4
    assert [row["attempt"] for row in capture["records"]] == ["stale-a", "stale-b"]

    def signature_ok(namespace, role, payload, signature, folder):
        sig = folder / "signature"
        sig.write_text(signature, encoding="utf-8")
        execution = subprocess.run(
            ["/usr/bin/ssh-keygen", "-Y", "verify", "-n", namespace, "-I", role, "-f",
             str(folder / "allowed_signers"), "-s", str(sig)],
            input=payload.encode(), capture_output=True, timeout=4,
        )
        assert execution.returncode == 0, (role, execution.stderr)

    request_ids = set()
    with TemporaryDirectory() as folder:
        folder = Path(folder)
        (folder / "allowed_signers").write_bytes(signers)
        for entry in capture["records"]:
            statement = json.loads(entry["statement"])
            expected_statement = {
                "schema": "agentcottage.m2.development-refusal-exchange.v1",
                "disposition": "revocation_refusal_observed", "attempt": entry["attempt"],
                "anchor_sha256": capture["anchor_sha256"], "signers_sha256": digest(signers),
            }
            for kind in ("prepared", "request", "refusal"):
                expected_statement[kind + "_sha256"] = digest(entry[kind].encode())
            assert statement == expected_statement
            signature_ok("agentcottage-m2-refusal-capture-development-v1", "observer", entry["statement"],
                         entry["observer_signature"], folder)

            payloads = {}
            for kind, role in (("prepared", "executor"), ("request", "executor"), ("refusal", "owner")):
                envelope = json.loads(entry[kind])
                signature_ok("agentcottage-m2-start-wire-v1", role, envelope["payload"], envelope["signature"], folder)
                payloads[kind] = json.loads(envelope["payload"])
            prepared, request, refusal = (payloads[name] for name in ("prepared", "request", "refusal"))
            preparation_pin = digest(json.loads(entry["prepared"])["payload"].encode())
            assert prepared["manifest_digest"] == capture["anchor_sha256"]
            assert prepared["signer_pin"] == digest(signers)
            assert request["prepared_digest"] == refusal["prepared_digest"] == preparation_pin
            assert refusal["kind"] == "start_denied_by_revocation" and request["kind"] == "start_request"
            assert refusal["requested_epoch"] == prepared["grant_epoch"] < refusal["current_epoch"] == capture["refused_epoch"]
            assert prepared["issued_at"] <= request["issued_at"] <= refusal["denied_at"] < request["expires_at"]
            assert request["expires_at"] <= prepared["expires_at"] and request["expires_at"] - request["issued_at"] <= 30
            request_ids.add(tuple(request["request_id"]))
    assert len(request_ids) == 2
    return {"scope": capture["scope"], "observer_signatures": 2, "native_signatures": 6,
            "distinct_requests": 2, "literal_bindings": 2, "live_device_evidence": False}


if __name__ == "__main__":
    print(json.dumps(audit(Path(sys.argv[1]), sys.argv[2]), sort_keys=True))

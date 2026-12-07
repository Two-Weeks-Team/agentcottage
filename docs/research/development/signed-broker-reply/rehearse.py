"""Run the existing reached-reply rehearsal through the signed common decoder."""

from contextlib import redirect_stdout
import hashlib
from importlib.util import module_from_spec, spec_from_file_location
import json
import subprocess
import sys
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from probe import encoded


def main():
    binary, frozen, projection, out = (Path(arg).resolve() for arg in sys.argv[1:])
    out.mkdir(parents=True)
    raw = out / "dispatches"
    raw.mkdir()
    prior = Path("docs/research/development/common-reply-boundary")
    common = load_common(prior / "rehearse.py")
    broker = common.load("fixture_broker", Path("docs/research/development/h1-stream/broker-fixture.py"))
    template = json.loads((broker.SIGNED / "signed.fixture.json").read_bytes())["rows"][0]
    endpoints = [("route", route["id"]) for route in template["case"]["routes"]]
    endpoints.append(("registry", "registry"))

    def key(actor):
        return Ed25519PrivateKey.from_private_bytes(hashlib.sha256(actor.encode()).digest())

    def signer(actor):
        return {"actor_ref": actor, "public_key_hex": key(actor).public_key().public_bytes_raw().hex()}

    observer = "public-independent-broker-observer"
    roster = encoded({"schema": "agentcottage.broker-roster-development.v1",
                      "endpoints": [{"channel": channel, "endpoint": endpoint,
                                     "signer": signer(common.origin(endpoint))}
                                    for channel, endpoint in endpoints],
                      "observer": signer(observer)})
    roster_file = out / "roster.json"
    roster_file.write_bytes(roster)
    roster_pin = common.sha(roster)
    calls = 0

    def admit(decoder, meter, scope_pin, sequence, channel, endpoint, reply):
        nonlocal calls
        calls += 1
        assert sequence == len(meter) + 1
        event = {"sequence": sequence, "channel": channel, "endpoint": endpoint, "charged": 1}
        meter.append(event)
        request = encoded({"schema": "agentcottage.broker-request-development.v1", "scope_sha256": scope_pin,
                           "sequence": sequence, "channel": channel, "endpoint": endpoint, "nonce": f"{calls:064x}"})
        request_pin = common.sha(request)
        frame = {"schema": common.SCHEMA, "scope_sha256": scope_pin, "sequence": sequence,
                 "endpoint": endpoint, "reply": reply}
        payload = (json.dumps(frame, sort_keys=True) + "\n").encode()
        reply_pin = common.sha(payload)
        statement = encoded({"domain": "agentcottage.broker-reply-signature.v1", "request_sha256": request_pin,
                             "roster_sha256": roster_pin, "reply_sha256": reply_pin})[:-1]
        actor = observer if reply["status"] in ("timeout", "unrecorded") else common.origin(endpoint)
        signed = encoded({"schema": "agentcottage.signed-broker-reply-development.v1", "frame_json": payload.decode(),
                          "signature_hex": key(actor).sign(statement).hex()})
        request_file = raw / f"{calls:03}-request.json"
        request_file.write_bytes(request)
        (raw / f"{calls:03}-input.json").write_bytes(signed)
        result = subprocess.run([str(decoder), "validate-signed-broker-response-development",
                                 str(request_file), request_pin, str(roster_file), roster_pin],
                                input=signed, capture_output=True, timeout=4, check=False)
        (raw / f"{calls:03}-process.json").write_bytes(encoded({"exit": result.returncode,
                                                               "stdout": result.stdout.decode(),
                                                               "stderr": result.stderr.decode()}))
        event.update(reply_sha256=reply_pin, decoder_exit=result.returncode)
        if result.returncode:
            assert result.returncode == 2 and not result.stdout
            event.update(outcome="invalid", diagnostic=result.stderr.decode().strip())
            return None
        assert not result.stderr
        value = json.loads(result.stdout)
        event["outcome"] = value["outcome"]
        return None if value["stop"] else value

    common.admit = admit
    sys.argv = [sys.argv[0], str(binary), str(frozen), str(projection)]
    with (out / "observed.json").open("w") as observed, redirect_stdout(observed):
        common.main()
    unsigned = subprocess.run([sys.executable, "-B", str(prior / "rehearse.py"),
                               str(binary), str(frozen), str(projection)],
                              check=True, capture_output=True, timeout=55).stdout
    (out / "unsigned-current.json").write_bytes(unsigned)
    assert (out / "observed.json").read_bytes() == unsigned
    retained = json.loads(unsigned)
    for additional in ("empty_wrong_origin", "explicit_empty"):
        del retained["registry"][additional]
    historical = (json.dumps(retained, sort_keys=True, indent=2) + "\n").encode()
    assert historical == (prior / "first.json").read_bytes()
    (out / "summary.json").write_bytes(encoded({"signed_dispatches": calls,
                                               "current_unsigned_projection_identical": True,
                                               "historical_projection_identical": True,
                                               "historical_projection_sha256": common.sha(historical)}))


def load_common(path):
    spec = spec_from_file_location("common_rehearsal", path)
    common = module_from_spec(spec)
    spec.loader.exec_module(common)
    return common


if __name__ == "__main__":
    main()

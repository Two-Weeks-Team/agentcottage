"""Independently verify the fixed transport observation in the public H1 replay."""

from collections import Counter
import hashlib
import json
from pathlib import Path
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


def digest(data):
    return hashlib.sha256(data).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def load(directory, name):
    return json.loads((directory / f"{name}.json").read_bytes())


def verify_observations(directory):
    scope = load(directory, "scope")
    observers = load(directory, "observations")["streams"]
    roster = load(directory, "roster")
    roles = [roster[key] for key in ("custodian", "launcher", "meter")] + [scope["observer"]]
    assert len({item["actor_ref"] for item in roles}) == len({item["public_key_hex"] for item in roles}) == 4
    assert scope["cost_roster_sha256"] == digest((directory / "roster.json").read_bytes())
    assert scope["plan_sha256"] == digest((directory / "plan.json").read_bytes())
    key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(scope["observer"]["public_key_hex"]))
    channels = {}
    records = {}
    for signed in observers:
        stream = signed["stream"]
        statement = {
            "domain": "agentcottage.h1.transport-coverage-signature.v1",
            "role": "transport_observer",
            "plan_sha256": scope["plan_sha256"],
            "roster_sha256": digest((directory / "scope.json").read_bytes()),
            "broker_cell_sha256": scope["cost_roster_sha256"],
            "item_sha256": digest(canonical(stream)),
        }
        key.verify(bytes.fromhex(signed["signature"]), canonical(statement))
        entries = stream["entries"]
        channel = stream["channel"]
        assert channel not in channels and stream["stop_ref"]
        assert stream["closing_index"] == len(entries)
        assert stream["entries_sha256"] == digest(canonical(entries))
        assert [entry["index"] for entry in entries] == list(range(1, len(entries) + 1))
        assert stream["opened_ms"] == scope["opened_ms"] and stream["stopped_ms"] == scope["stopped_ms"]
        times = [entry["observed_ms"] for entry in entries]
        assert times == sorted(times) and all(scope["opened_ms"] <= when < scope["stopped_ms"] for when in times)
        channels[channel] = len(entries)
        for entry in entries:
            request = json.loads(entry["request_json"])
            assert request["channel"] == channel and request["nonce"] not in records
            records[request["nonce"]] = {
                "run": entry["run"], "request_sha256": digest(entry["request_json"].encode()),
                "channel": channel, **entry["disposition"],
            }
    assert set(channels) == {"route", "registry"}
    return channels, records


def verify(folder):
    complete = folder / "complete"
    omitted = folder / "joint-omission"
    trust_empty = folder / "closed-empty-registry"
    captures = (complete / "observations.json").read_bytes()
    assert captures == (omitted / "observations.json").read_bytes()
    assert captures != (trust_empty / "observations.json").read_bytes()
    assert (complete / "scope.json").read_bytes() == (omitted / "scope.json").read_bytes()
    channels, records = verify_observations(complete)
    attempted = {nonce: row for nonce, row in records.items() if row["state"] == "attempted"}
    assert Counter(row["state"] for row in records.values()) == {"attempted": 96, "cancelled_before_send": 1}

    def meter(directory):
        source = load(directory, "cost")["meter"]
        projected = {row["nonce"]: {
            "run": row["run"], "request_sha256": row["request_sha256"], "channel": row["channel"],
            "state": "attempted", "outcome": row["event"]["outcome"],
        } for row in source}
        assert len(source) == len(projected) and all(row["units"] == 1 for row in source)
        return projected

    assert meter(complete) == attempted
    omitted_meter = meter(omitted)
    assert len(omitted_meter) == 94 and all(attempted[nonce] == row for nonce, row in omitted_meter.items())
    removed = {nonce: row for nonce, row in attempted.items() if nonce not in omitted_meter}
    assert {row["outcome"] for row in removed.values()} == {"timeout", "delivered"}
    assert {row["channel"] for row in removed.values()} == {"registry"}
    omission_result = load(omitted, "stdout")
    assert omission_result["report"] is None
    assert omission_result["coverage"]["confirmed_attempts"] == 96
    assert omission_result["coverage"]["matched_attempts"] == 94
    issues = omission_result["coverage"]["issues"]
    assert len(issues) == 2 and {item["nonce"] for item in issues} == removed.keys()
    assert all(item["kind"] == "transport_only" for item in issues)

    empty_channels, empty_attempts = verify_observations(trust_empty)
    assert empty_channels["registry"] == 0 and empty_attempts == omitted_meter
    assert load(trust_empty, "stdout")["report"] is not None
    return {
        "scope": "public H1 development observer fixture", "same_signed_observations_sha256": digest(captures),
        "observer_stream_entries": channels, "confirmed_attempts": len(attempted), "cancelled": 1,
        "omitted_attempts": removed, "omission_report_emitted_score": False,
        "closed_empty_observer_entries": empty_channels,
        "different_signed_observations_sha256": digest((trust_empty / "observations.json").read_bytes()),
    }


if __name__ == "__main__":
    target, = sys.argv[1:]
    print(json.dumps(verify(Path(target)), indent=2, sort_keys=True))

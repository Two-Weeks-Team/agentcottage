"""Replay public synthetic evidence for the independent H1 capture gate."""

import copy
import importlib.util
import json
import subprocess
import sys
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

ROOT = Path("docs/research/development")
path = ROOT / "h1-authenticated-costs" / "probe.py"
spec = importlib.util.spec_from_file_location("cost_fixture", path)
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)
encode, pin = fixture.encode, fixture.pin

OBS_KEY = Ed25519PrivateKey.from_private_bytes(bytes([29]) * 32)
CHANNELS = ("route", "registry")
LEGACY = "score-h1-crossed-authenticated-costs-development"
COVERED = "score-h1-crossed-transport-covered-development"


def sign(key, role, payload, domain, plan_pin, roster_pin, context_pin):
    statement = {
        "domain": domain, "role": role, "item_sha256": pin(payload),
        "plan_sha256": plan_pin, "roster_sha256": roster_pin,
        "broker_cell_sha256": context_pin,
    }
    return key.sign(encode(statement)).hex()


def main(transport_version=1, check_order=False):
    binary, destination = map(lambda arg: Path(arg).resolve(), sys.argv[1:])
    destination.mkdir()
    plan, oracle = fixture.directory()
    plan_pin = pin(plan)
    runs, costs = fixture.captured(plan, oracle, [("complete", 1, 0)], gaps=True, meter_version=2)
    roster = {
        "schema": "agentcottage.h1.physical-cost-roster-development.v1",
        "plan_sha256": plan_pin, "oracle_sha256": pin(oracle), "attempt_nonce": "ab" * 32,
        **{role: {"actor_ref": f"fixture-{role}", "public_key_hex": key.public_key().public_bytes_raw().hex()}
           for role, key in fixture.KEYS.items()},
    }
    roster_pin = pin(roster)
    scope = {
        "schema": "agentcottage.h1.transport-coverage-scope-development.v1",
        "plan_sha256": plan_pin, "cost_roster_sha256": roster_pin,
        "opened_ms": 1000, "stopped_ms": 3000,
        "observer": {"actor_ref": "fixture-transport-observer",
                     "public_key_hex": OBS_KEY.public_key().public_bytes_raw().hex()},
    }
    observations = {channel: [] for channel in CHANNELS}
    meters = {row["event"]["id"]: row for row in costs["meter"]}
    for launch in costs["launches"]:
        meter = meters[launch["id"]]
        entry = {
            "run": launch["run"], "request_json": launch["request_json"],
            "disposition": {"state": "attempted", "outcome": meter["event"]["outcome"]},
        }
        if transport_version == 2:
            entry["phase"] = launch["phase"]
            entry["disposition"]["dispatch_ordinal"] = json.loads(launch["request_json"])["sequence"]
        observations[meter["channel"]].append(entry)
    cancellation = copy.deepcopy(observations["registry"][0])
    request = json.loads(cancellation["request_json"])
    request.update(nonce="2a" * 32, sequence=3)
    cancellation["request_json"] = encode(request).decode()
    cancellation["disposition"] = {"state": "cancelled_before_send"}
    observations["registry"].append(cancellation)
    by_channel = {
        channel: {"channel": channel, "opened_ms": 1000, "stopped_ms": 3000,
                  "stop_ref": f"fixture-stop-{channel}", "entries": [
                      {**entry, "index": index, "observed_ms": 1000 + index}
                      for index, entry in enumerate(observations[channel], 1)]}
        for channel in CHANNELS
    }

    def seal(streams, pair_scope=scope, key=OBS_KEY):
        signed = []
        for stream in streams.values():
            payload = {**stream, "closing_index": len(stream["entries"]),
                       "entries_sha256": pin(stream["entries"])}
            signature = sign(key, "transport_observer", payload,
                             f"agentcottage.h1.transport-coverage-signature.v{transport_version}",
                             plan_pin, pin(pair_scope), roster_pin)
            signed.append({"stream": payload, "signature": signature})
        return {"schema": f"agentcottage.h1.transport-observations-development.v{transport_version}",
                "streams": signed}

    captures = seal(by_channel)

    def invoke(name, expected, *, cells=runs, cost=costs, scoped=scope, observed=captures,
               command=COVERED, diagnostic=None):
        output = destination / name
        output.mkdir()
        ledger_pin = pin(cells)
        payloads = (cost["assignments"], cost["launches"],
                    {"meter": cost["meter"], "allocation_pins": cost["allocation_pins"]})
        signatures = {role: sign(fixture.KEYS[role], role, payload,
                                 "agentcottage.h1.physical-cost-signature.v2",
                                 plan_pin, roster_pin, ledger_pin)
                      for role, payload in zip(fixture.ROLES, payloads)}
        args = [str(binary), command]
        inputs = [("plan", plan), ("oracle", oracle), ("runs", cells), ("roster", roster),
                  ("cost", {**cost, "signatures": signatures})]
        if command == COVERED:
            inputs += [("scope", scoped), ("observations", observed)]
        for label, value in inputs:
            target = output / f"{label}.json"
            target.write_bytes(encode(value))
            args += [str(target), pin(value)]
        result = subprocess.run(args, capture_output=True, timeout=25, check=False)
        (output / "stdout.json").write_bytes(result.stdout)
        (output / "stderr.log").write_bytes(result.stderr)
        (output / "exit.txt").write_text(f"{result.returncode}\n")
        assert result.returncode == expected, (name, result.returncode, result.stderr[:300])
        if diagnostic:
            assert not result.stdout and diagnostic in result.stderr.decode(), (name, result.stderr)
            return {"exit": expected, "diagnostic": diagnostic}
        assert not result.stderr
        return json.loads(result.stdout)

    omitted_runs, omitted_costs = copy.deepcopy((runs, costs))
    prep = {row["event"]["id"] for row in costs["meter"] if row["event"]["phase"] == "before_episode"}
    assert len(prep) == 2
    fixture.remove_costs(omitted_runs["cells"][0], omitted_costs, prep)
    old = invoke("legacy-omission", 1, cells=omitted_runs, cost=omitted_costs, command=LEGACY)
    assert old["report"]["cells"][0]["arms"]["candidate"]["charged"] == 16

    complete = invoke("complete", 1)
    assert complete["report"]["cells"][0]["arms"]["candidate"]["charged"] == 18
    assert complete["coverage"]["cancelled_before_send"] == 1
    assert complete["coverage"]["confirmed_attempts"] == len(costs["meter"])
    assert complete["coverage"]["issues"] == []
    omission = invoke("joint-omission", 1, cells=omitted_runs, cost=omitted_costs)
    assert omission["report"] is None
    assert omission["coverage"]["confirmed_attempts"] == len(costs["meter"])
    assert [item["kind"] for item in omission["coverage"]["issues"]] == ["transport_only"] * 2
    assert [item["observed"]["outcome"] for item in omission["coverage"]["issues"]] == [
        "timeout", "delivered"]
    assert (destination / "complete/observations.json").read_bytes() == (
        destination / "joint-omission/observations.json").read_bytes()
    empty_registry = {**by_channel, "registry": {**by_channel["registry"], "entries": []}}
    zero_registry = invoke("closed-empty-registry", 1, cells=omitted_runs, cost=omitted_costs,
                           observed=seal(empty_registry))
    assert zero_registry["report"] is not None
    assert zero_registry["coverage"]["confirmed_attempts"] == len(costs["meter"]) - len(prep)

    def changed(name, mutate, expected_kind):
        changed_streams = copy.deepcopy(by_channel)
        mutate(changed_streams)
        result = invoke(name, 1, observed=seal(changed_streams))
        assert result["report"] is None
        assert [issue["kind"] for issue in result["coverage"]["issues"]] == [expected_kind]
        return result["coverage"]["confirmed_attempts"]

    foreign = changed("foreign-run", lambda streams: streams["registry"]["entries"][-1].update(
        run="outside-custody", disposition={"state": "attempted", "outcome": "timeout",
                                            **({"dispatch_ordinal": 3} if transport_version == 2 else {})}),
        "unassigned_attempt")
    missing = changed("ledger-only", lambda streams: streams["route"]["entries"].pop(), "ledger_only")
    pending = changed("pending", lambda streams: streams["registry"]["entries"][-1].update(
        disposition={"state": "pending"}), "pending_boundary")
    mismatch = changed("outcome-mismatch", lambda streams: streams["registry"]["entries"][0]["disposition"].update(
        outcome="empty"), "mismatched_attempt")
    assert (foreign, missing, pending, mismatch) == (
        len(costs["meter"]) + 1, len(costs["meter"]) - 1, len(costs["meter"]), len(costs["meter"]))

    wrong_window = copy.deepcopy(by_channel)
    wrong_window["route"]["entries"][0]["observed_ms"] = scope["stopped_ms"]
    gap = copy.deepcopy(by_channel)
    gap["route"]["entries"][0]["index"] = 0
    duplicated = copy.deepcopy(by_channel)
    duplicated["registry"]["entries"][-1]["request_json"] = observations["registry"][0]["request_json"]
    shared_scope = {**scope, "observer": roster["meter"]}
    key_only_scope = {**scope, "observer": {**roster["meter"], "actor_ref": "other-actor"}}
    actor_only_scope = {**scope, "observer": {**scope["observer"], "actor_ref": "fixture-meter"}}
    refusals = {
        "missing-stream": invoke("missing-stream", 2, observed=seal({"route": by_channel["route"]}),
                                 diagnostic="one closed stream for each authorized channel"),
        "wrong-window": invoke("wrong-window", 2, observed=seal(wrong_window), diagnostic="stream entry window"),
        "sequence-gap": invoke("sequence-gap", 2, observed=seal(gap), diagnostic="stream entry sequence"),
        "reused-nonce": invoke("reused-nonce", 2, observed=seal(duplicated), diagnostic="reused transport nonce"),
        "shared-role": invoke("shared-role", 2, scoped=shared_scope, observed=seal(by_channel, shared_scope,
                              fixture.KEYS["meter"]), diagnostic="distinct actor identities and keys"),
        "shared-key": invoke("shared-key", 2, scoped=key_only_scope, observed=seal(
                             by_channel, key_only_scope, fixture.KEYS["meter"]),
                             diagnostic="distinct actor identities and keys"),
        "shared-actor": invoke("shared-actor", 2, scoped=actor_only_scope,
                               observed=seal(by_channel, actor_only_scope),
                               diagnostic="distinct actor identities and keys"),
        "foreign-signature": invoke("foreign-signature", 2, observed=seal(by_channel, key=fixture.KEYS["meter"]),
                                    diagnostic="transport observer signature failed"),
    }
    summary = {"known_attempts": len(costs["meter"]), "jointly_omitted_charges": len(prep),
               "original_candidate_charges": 16, "covered_candidate_charges": 18,
               "closed_empty_registry_attempts": zero_registry["coverage"]["confirmed_attempts"],
               "separately_observed": {"foreign": foreign, "missing": missing, "pending": pending,
                                       "mismatch": mismatch}, "refusals": refusals}
    if check_order:
        reversed_stream = copy.deepcopy(by_channel)
        entries = reversed_stream["registry"]["entries"]
        entries[0], entries[1] = entries[1], entries[0]
        for index, entry in enumerate(entries, 1):
            entry.update(index=index, observed_ms=1000 + index)
        reversed_attempts = invoke("reversed-preparations", 1, observed=seal(reversed_stream))
        assert reversed_attempts["report"] is None
        assert [issue["kind"] for issue in reversed_attempts["coverage"]["issues"]] == [
            "dispatch_order_mismatch"]
        wrong_ordinal = copy.deepcopy(by_channel)
        wrong_ordinal["registry"]["entries"][1]["disposition"]["dispatch_ordinal"] = 3
        contradictory = invoke("contradictory-dispatch-ordinal", 1, observed=seal(wrong_ordinal))
        assert contradictory["report"] is None
        assert [issue["kind"] for issue in contradictory["coverage"]["issues"]] == [
            "dispatch_order_mismatch"]
        wrong_phase = copy.deepcopy(by_channel)
        wrong_phase["registry"]["entries"][0]["phase"] = "during_episode"
        phase_result = invoke("contradictory-dispatch-phase", 1, observed=seal(wrong_phase))
        assert phase_result["report"] is None
        assert [issue["kind"] for issue in phase_result["coverage"]["issues"]] == [
            "dispatch_order_mismatch"]

        mixed_runs, mixed_costs = copy.deepcopy((omitted_runs, omitted_costs))
        mixed_runs["cells"][0]["allocation"]["rows"][0]["beneficiaries"] = ["frozen_r21"]
        mixed_costs["allocation_pins"][0]["sha256"] = pin(mixed_runs["cells"][0]["allocation"])
        mixed = invoke("joint-omission-with-invalid-allocation", 1, cells=mixed_runs, cost=mixed_costs)
        assert mixed["report"] is None and mixed["coverage"]["confirmed_attempts"] == len(costs["meter"])
        assert len(mixed["coverage"]["issues"]) == 2
        assert mixed["submitted_ledger"]["status"] == "invalid"
        assert "allocation omits the request payer" in mixed["submitted_ledger"]["diagnostic"]
        summary["dispatch_controls"] = {
            "reversed": reversed_attempts["coverage"]["confirmed_attempts"],
            "wrong_ordinal": contradictory["coverage"]["confirmed_attempts"],
            "wrong_phase": phase_result["coverage"]["confirmed_attempts"],
            "mixed": mixed["submitted_ledger"]["status"],
        }
    (destination / "summary.json").write_bytes(encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

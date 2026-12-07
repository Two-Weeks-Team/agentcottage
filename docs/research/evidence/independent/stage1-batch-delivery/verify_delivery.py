"""Audit every archived two-arm transcript without running either policy."""
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

DELIVERY_PIN = "fa87ce3faf766426b0e34bb792cbdb490b82467f7b89706459cde027f01c4d8e"
BATCH_PIN = "14283f59256ae2488998c724a44a1353c13fa27f637449983983bc05d3a1f8b6"
MODES = ("route", "partial_preload", "full_preload")
CAP = 18
EXPECTED_SENSITIVITY = {
    "route": [15, 3, 0, 0],
    "partial_preload": [48, 48, 36, 12],
    "full_preload": [48, 48, 48, 48],
}


def digest(data):
    return sha256(data).hexdigest()


def archive_members(path, pin):
    raw = path.read_bytes()
    if digest(raw) != pin:
        raise SystemExit("disclosed input differs from its pinned archive bytes")
    with tarfile.open(fileobj=BytesIO(raw), mode="r:gz") as archive:
        return {entry.name: archive.extractfile(entry).read() for entry in archive if entry.isfile()}


def load(records, name):
    return json.loads(records[name])


def baseline(batch):
    prefix = "one-batch"
    prep = f"{prefix}/observations/preparation"
    oracle = {row["root"]: row for row in load(batch, f"{prefix}/admitted/oracle.json")["rows"]}
    processes = load(batch, f"{prefix}/admitted/source.json")["processes"]
    directories, schedule, response = {}, {}, {}
    for process in processes:
        terminal = json.loads(process["terminal_json"])
        case_id = terminal["case_id"]
        if ".candidate." in process["run"]:
            directories[case_id] = json.loads(process["startup_json"])["directory_json"]
        if ".schedule_broadcast." in process["run"]:
            schedule[case_id] = terminal["attempts"]
            response[case_id] = {
                route: json.loads(read["consumed_json"])["route_reply"]
                for route, read in zip(terminal["attempts"], process["reads"], strict=True)
            }
    assert directories.keys() == schedule.keys() == response.keys() == oracle.keys()
    assert len(oracle) == 12 and sum(map(len, schedule.values())) == 26
    trust = batch[f"{prep}/trust.json"]
    keys = {row["role"]: Ed25519PublicKey.from_public_bytes(bytes.fromhex(row["public_key_hex"]))
            for row in json.loads(trust)["witnesses"]}
    batch_input = batch[f"{prep}/acquire/batch.json"]
    prep_output = batch[f"{prep}/acquire/stdout.json"]
    statements = {row["case_id"]: row["prepared"]["statement"].encode()
                  for row in json.loads(prep_output)["rows"]}
    assert len(statements) == 4 and set(keys) == {1, 2, 3}
    return {"oracle": oracle, "directories": directories, "schedule": schedule,
            "replies": response, "trust": trust, "keys": keys, "batch": batch_input,
            "preparation": prep_output, "statements": statements, "closure": tuple(statements)}


def signatures(rows, witness_roles, payload, keys):
    if payload is None:
        assert rows == []
        return
    assert [row["witness"] for row in rows] == witness_roles
    for row in rows:
        keys[row["witness"]].verify(bytes.fromhex(row["signature_hex"]), payload)


def rejects_own_scope(rows, keys, payload):
    for row in rows:
        try:
            keys[row["witness"]].verify(bytes.fromhex(row["signature_hex"]), payload)
        except InvalidSignature:
            continue
        raise AssertionError("foreign preload validates against the requested source scope")


def transcript(record, case_id, oracle):
    assert record["exit"] == 0 and not record["remaining_stdout"] and not record["stderr"]
    frames = record["frames"]
    terminal = json.loads(frames[-1]["stdout"])
    assert terminal["type"] == "finished" and terminal["case_id"] == case_id
    assert terminal["source"] == oracle["source"] and terminal["grant"] == oracle["grant"]
    routes = {}
    for ordinal, (outbound, inbound) in enumerate(zip(frames[:-1:2], frames[1:-1:2], strict=True), 1):
        dispatch, delivered = json.loads(outbound["stdout"]), json.loads(inbound["stdin"])
        assert dispatch["type"] == "dispatch" and dispatch["sequence"] == delivered["sequence"] == ordinal
        route = dispatch["route"]
        assert route == delivered["route"] and route not in routes
        routes[route] = delivered["response"]
    assert list(routes) == terminal["attempts"]
    return terminal, routes


def check_delivery(arms, base, report, case_id):
    closure, mode, mask = base["closure"], report["mode"], report["mask"]
    roles = [role for role in (1, 2, 3) if role != report["erased_witness"]]
    keys, statements = base["keys"], base["statements"]
    candidate, candidate_replies = transcript(arms["candidate"], case_id, base["oracle"][case_id])
    broadcast, broadcast_replies = transcript(arms["schedule_broadcast"], case_id, base["oracle"][case_id])
    assert arms["candidate"]["startup"] == arms["schedule_broadcast"]["startup"]
    startup = json.loads(arms["candidate"]["startup"])
    assert startup["directory_json"] == base["directories"][case_id]
    assert startup["trust_json"].encode() == base["trust"]
    assert not broadcast["relied_on_proof"] and broadcast["preloaded_checks"] == []
    assert list(broadcast_replies) == base["schedule"][case_id]
    assert all(broadcast_replies[route] == reply for route, reply in candidate_replies.items())

    has_closure = case_id in closure
    if mode == "foreign_preload" and has_closure:
        foreign_case = closure[(closure.index(case_id) + 1) % len(closure)]
        preload_statement = statements[foreign_case]
    elif (mode == "partial_preload" and case_id in closure[::2]) or (mode == "full_preload" and has_closure):
        preload_statement = statements[case_id]
    else:
        preload_statement = None
    preload = json.loads(startup["preloaded_json"])
    signatures(preload, roles, preload_statement, keys)
    if preload and mode == "foreign_preload":
        rejects_own_scope(preload, keys, statements[case_id])
    expected_checks = [{"witness": role, "verified": mode != "foreign_preload"} for role in roles] if preload else []
    assert candidate["preloaded_checks"] == expected_checks
    if preload and mode != "foreign_preload":
        assert candidate["relied_on_proof"] and not candidate_replies
    if mode == "undistributed":
        assert not candidate["relied_on_proof"] and candidate_replies == broadcast_replies

    carrier = None
    if has_closure and mode != "undistributed":
        position = closure.index(case_id)
        carrier = base["schedule"][case_id][int(bool(mask & (1 << position)))]
    for route, response in broadcast_replies.items():
        plan_reply = base["replies"][case_id][route]
        ordinary = {key: value for key, value in response.items() if key != "attachments"}
        frozen_ordinary = {key: value for key, value in plan_reply.items() if key != "attachments"}
        assert ordinary == frozen_ordinary
        signatures(response["attachments"], roles, statements[case_id] if route == carrier else None, keys)
    return {"root": case_id, "exact": True, "grant": candidate["grant"],
            "candidate": len(candidate_replies), "broadcast": len(broadcast_replies),
            "verified_startup_witnesses": sum(row["verified"] for row in expected_checks)}


def check_archive(records, base):
    all_profiles = []
    preparation_hashes = {label: Counter() for label in ("request", "input", "stdout")}
    for erased in (1, 2, 3):
        shard = load(records, f"{erased}/profiles.json")
        expected = {(mask, mode) for mask in range(16) for mode in MODES}
        if erased == 1:
            expected.update({(15, "foreign_preload"), (15, "undistributed")})
        assert len(shard) == len(expected) and {(row["mask"], row["mode"]) for row in shard} == expected
        assert records[f"{erased}/trust.json"] == base["trust"]
        for profile in shard:
            assert profile["erased_witness"] == erased
            prefix = f"{erased}/{profile['mask']:02}-{profile['mode']}"
            for label in preparation_hashes:
                raw = records[f"{prefix}/preparation-{label}.json"]
                preparation_hashes[label][digest(raw)] += 1
            assert records[f"{prefix}/preparation-input.json"] == base["batch"]
            assert records[f"{prefix}/preparation-stdout.json"] == base["preparation"]
            assert records[f"{prefix}/preparation-exit.txt"] == b"0\n"
            assert not records[f"{prefix}/preparation-stderr.log"]
            request = load(records, f"{prefix}/preparation-request.json")
            assert request == {"endpoint": "local-batch-preparation", "batch_sha256": digest(base["batch"]),
                               "trust_sha256": digest(base["trust"]), "payer": "candidate"}
            declared = {row["root"]: row for row in profile["decisions"]}
            assert declared.keys() == base["oracle"].keys() and len(profile["decisions"]) == 12
            for case in base["oracle"]:
                arms = {arm: load(records, f"{prefix}/{case}-{arm}.json")
                        for arm in ("candidate", "schedule_broadcast")}
                assert check_delivery(arms, base, profile, case) == declared[case]
            assert sum(row["candidate"] for row in declared.values()) == profile["inquiry"]
            assert sum(row["broadcast"] for row in declared.values()) == profile["broadcast"] == 26
            assert profile["source_exact"] == 12 and profile["paired_source_losses"] == profile["grant_errors"] == 0
            assert profile["preparation"] == 1 and profile["charged"] == profile["inquiry"] + 1
            assert profile["passed"] == (profile["charged"] <= CAP)
            all_profiles.append({key: value for key, value in profile.items() if key != "decisions"})
    assert len(all_profiles) == 146
    assert all(len(count) == 1 and sum(count.values()) == 146 for count in preparation_hashes.values())
    return all_profiles, preparation_hashes


def summarize(profiles):
    observed, sensitivity = {}, {}
    for mode in (*MODES, "foreign_preload", "undistributed"):
        charges = [row["charged"] for row in profiles if row["mode"] == mode]
        observed[mode] = {"profiles": len(charges), "pass": sum(cost <= CAP for cost in charges),
                          "min_contacts": min(charges), "max_contacts": max(charges)}
        if mode in MODES:
            sensitivity[mode] = [sum(cost + extra <= CAP for cost in charges) for extra in range(4)]
    assert sensitivity == EXPECTED_SENSITIVITY
    assert observed["foreign_preload"]["max_contacts"] == 21
    assert observed["undistributed"]["max_contacts"] == 27
    return observed, sensitivity


def main():
    delivery_path, batch_path = map(Path, sys.argv[1:])
    delivery = archive_members(delivery_path, DELIVERY_PIN)
    batch = archive_members(batch_path, BATCH_PIN)
    profiles, preparation_hashes = check_archive(delivery, baseline(batch))
    observed, sensitivity = summarize(profiles)
    route_envelope = [row for row in profiles if row["mode"] == "route" and row["mask"].bit_count() <= 2]
    route_passing = sum(row["passed"] for row in route_envelope)
    assert len(route_envelope) == 33 and route_passing == 15
    result = {
        "scope": "disclosed_local_development_delivery_fixture",
        "archive_sha256": DELIVERY_PIN, "baseline_archive_sha256": BATCH_PIN,
        "paired_cases": len(profiles) * 12, "inquiry_processes": len(profiles) * 24,
        "observed_preparation_calls": len(profiles), "preparation_hash_multiplicities": preparation_hashes,
        "verified_broadcast_contacts": 26, "integer_candidate_cap": CAP,
        "observed": observed, "profiles": profiles,
        "route_only_at_most_two_missing": {"profiles": len(route_envelope), "pass": route_passing},
        "conditional_additional_candidate_contacts": {"increments": [0, 1, 2, 3], "profiles_passing": sensitivity},
    }
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

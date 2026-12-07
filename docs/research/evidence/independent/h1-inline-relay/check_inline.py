"""Reconcile reached frames and witness signatures against the disclosed source archives."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


def digest(raw):
    return sha256(raw).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def prior_oracle(archive_path):
    with tarfile.open(archive_path, "r:gz") as archive:
        def extract(name):
            return archive.extractfile("one-batch/" + name).read()

        oracle = {row["root"]: row for row in json.loads(extract("admitted/oracle.json"))["rows"]}
        statements = {row["case_id"]: row["prepared"] for row in json.loads(extract(
            "observations/preparation/acquire/stdout.json"))["rows"]}
        source = json.loads(extract("admitted/source.json"))
    offered = {}
    directories = {}
    for row in source["processes"]:
        if ".schedule_broadcast." in row["run"]:
            terminal = json.loads(row["terminal_json"])
            offered[terminal["case_id"]] = {route: json.loads(reached["consumed_json"])["route_reply"]
                                           for route, reached in zip(terminal["attempts"], row["reads"], strict=True)}
        if row["interface"] == "modern_stream":
            directory = json.loads(row["startup_json"])["directory_json"]
            directories[json.loads(directory)["id"]] = directory
    assert len(oracle) == len(directories) == len(offered) == 12 and len(statements) == 4
    return oracle, statements, offered, directories


def verify_trace(raw, root, source, offered, startup, carrier, witness, keys, directory_pin, trust_pin):
    assert raw["exit"] == 0 and not raw["stderr"] and not raw["remaining_stdout"]
    assert json.loads(raw["startup"]) == startup
    terminal = json.loads(raw["terminal"])
    assert "preloaded_checks" not in terminal and terminal["case_id"] == root
    assert terminal["grant"] == source["grant"] and terminal["source"] == source["source"]
    expected = list(offered)
    assert terminal["attempts"] == expected[:len(raw["turns"])]
    invocations = 0
    for sequence, (turn, route) in enumerate(zip(raw["turns"], expected), 1):
        assert json.loads(turn["request"]) == {"type": "dispatch", "sequence": sequence, "route": route}
        reply = json.loads(turn["reply"])
        assert reply["sequence"] == sequence and reply["route"] == route
        ordinary = reply["response"]
        assert {**ordinary, "attachments": []} == {**offered[route], "attachments": []}
        prepared = turn["local_witness"]
        assert (prepared is not None) == (carrier == sequence)
        if prepared is None:
            assert not ordinary["attachments"]
            continue
        invocations += 1
        assert prepared["exit"] == 0 and not prepared["stderr"]
        output = json.loads(prepared["stdout"])
        assert output["prepared"] == witness and output["directory_sha256"] == directory_pin
        assert output["trust_sha256"] == trust_pin
        attachments = ordinary["attachments"]
        assert len(attachments) == 2 and {item["witness"] for item in attachments} == keys.keys()
        for item in attachments:
            keys[item["witness"]].verify(bytes.fromhex(item["signature_hex"]), witness["statement"].encode())
    return len(terminal["attempts"]), invocations


def main():
    prior, replay, image_values, output = (Path(arg) for arg in sys.argv[1:])
    oracle, statements, offered, directories = prior_oracle(prior)
    total = Counter()
    outcomes = []
    for erased in (1, 2, 3):
        shard = replay / str(erased)
        trust_raw = (shard / "trust.json").read_bytes()
        trust = json.loads(trust_raw)
        trust_pin = digest(trust_raw)
        assert len({row["actor_ref"] for row in trust["witnesses"]}) == 3
        assert len({row["public_key_hex"] for row in trust["witnesses"]}) == 3
        keys = {row["role"]: Ed25519PublicKey.from_public_bytes(bytes.fromhex(row["public_key_hex"]))
                for row in trust["witnesses"] if row["role"] != erased}
        snapshots = {row["case_id"]: row for row in trust["snapshots"]}
        witness_pins = {}
        for root, pinned in directories.items():
            assert pinned.encode() == (shard / f"{root}-directory.json").read_bytes()
            if root in statements:
                witness_dir = (shard / f"{root}-witness-directory.json").read_bytes()
                neutral = json.loads(witness_dir)
                assert neutral.pop("coverage") is neutral.pop("false_claim_day") is None
                assert neutral.pop("observer_fault") == "none"
                for route in neutral["routes"]:
                    assert route.pop("receipt") is None
                assert neutral == json.loads(pinned)
                snapshot = (shard / f"{root}-capture.json").read_bytes()
                assert digest(snapshot) == snapshots[root]["snapshot_sha256"] == statements[root]["snapshot_sha256"]
                statement = json.loads(statements[root]["statement"])
                assert statement["case_id"] == root and statement["trust_sha256"] == trust_pin
                assert statement["snapshot_sha256"] == digest(snapshot)
                assert statement["schedule_routes"] == list(offered[root])
                assert statement["grant_epoch"] == snapshots[root]["grant_epoch"]
                assert statement["valid_from_tick"] <= statement["tick"] < statement["expires_at_tick"]
                witness_pins[root] = digest(witness_dir)
        for profile in read(shard / "profiles.json"):
            mask, condition = profile["mask"], profile["condition"]
            assert erased == profile["erased_witness"]
            selected = shard / f"{mask:02}-{condition}"
            counts = Counter()
            for root, row in oracle.items():
                candidate = read(selected / f"{root}-candidate.json")
                broadcast = read(selected / f"{root}-broadcast.json")
                assert candidate["startup"] == broadcast["startup"]
                assert candidate["turns"] == broadcast["turns"][:len(candidate["turns"])]
                startup = {"schema": "agentcottage.h1.pinned-stream-development.v1",
                           "directory_json": directories[root], "trust_json": trust_raw.decode()}
                carrier = (1 + bool(mask & (1 << list(statements).index(root)))
                           if root in statements and condition != "undistributed" else None)
                for name, raw in (("candidate", candidate), ("broadcast", broadcast)):
                    attempts, local = verify_trace(raw, root, row, offered[root], startup, carrier, statements.get(root),
                                                   keys, witness_pins.get(root), trust_pin)
                    assert local == int(carrier is not None)
                    counts[name] += attempts
                    counts["local_" + name] += local
                    total["processes"] += 1
            prep = selected / "preparation-request.json"
            separate = int(prep.exists())
            if separate:
                assert condition == "separate" and (selected / "preparation-exit.txt").read_text() == "0\n"
                assert not (selected / "preparation-stderr.log").stat().st_size
                charge = read(prep)
                assert charge["endpoint"] == "local-batch-preparation" and charge["payer"] == "candidate"
                assert charge["batch_sha256"] == digest((selected / "preparation-input.json").read_bytes())
            charged = counts["candidate"] + separate
            assert (charged, counts["broadcast"], counts["local_candidate"] + counts["local_broadcast"]) == (
                profile["charged"], 26, profile["local_witness_operations"])
            assert profile["budget_pass"] == (charged <= 18)
            total.update(counts)
            total["separate_preparations"] += separate
            outcomes.append({"erased_witness": erased, "mask": mask, "condition": condition,
                             "charged_candidate": charged, "broadcast": counts["broadcast"],
                             "candidate_local_witness": counts["local_candidate"],
                             "broadcast_local_witness": counts["local_broadcast"], "headroom": 18 - charged})

    inline = [row for row in outcomes if row["condition"] == "inline"]
    assert {(row["erased_witness"], row["mask"]) for row in inline} == {(r, m) for r in (1, 2, 3) for m in range(16)}
    controls = {row["condition"]: row for row in outcomes if row["condition"] != "inline"}
    assert {mode: row["charged_candidate"] for mode, row in controls.items()} == {"separate": 19, "undistributed": 26}
    assert len(outcomes) == 50 and total["processes"] == 1200 and total["separate_preparations"] == 1
    assert total["local_candidate"] == total["local_broadcast"] == 196
    envelope = [row for row in inline if row["mask"].bit_count() <= 2]
    assert len(envelope) == 33 and all(row["headroom"] >= 0 for row in envelope)
    assert sum(row["headroom"] < 0 for row in inline) == 15
    extra = {str(n): sum(row["headroom"] >= n for row in envelope) for n in (0, 1, 2, 4)}
    plotted = read(image_values)
    for row in plotted["by_missing_first_attachment"]:
        selected = [result for result in inline if result["mask"].bit_count() == row["lost"]]
        assert len(selected) == row["profiles"] and {item["charged_candidate"] for item in selected} == {row["inline"]}
        assert row["separate"] == row["inline"] + 1
    assert plotted["primary_profiles_qualified"] == 0
    result = {"scope": "project_internal_disclosed_two_arm_development_replay", "observed": dict(total),
              "case_pairs": 600, "verified_witness_signatures": 2 * (total["local_candidate"] + total["local_broadcast"]),
              "primary_profiles_qualified": 0, "profile_rows": outcomes,
              "conditional_in_envelope_passes_by_added_candidate_contacts": extra}
    output.write_text(json.dumps(result, sort_keys=True, separators=(",", ":")) + "\n")
    print(f"Reconciled 1,200 processes, 392 local witness preparations, 784 signatures and 50 profiles. Headroom: {extra}.")


if __name__ == "__main__":
    main()

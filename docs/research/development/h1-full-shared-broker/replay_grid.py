"""Run one frozen witness shard, adding the actual historical schedule path."""

import argparse
import gzip
from hashlib import sha256
import importlib.util
from io import BytesIO
import json
from pathlib import Path
import tarfile


HERE = Path(__file__).resolve().parent


def digest(raw):
    return sha256(raw).hexdigest()


def profiles(contract, witness):
    assert witness in contract["witness_omissions"]
    rows = []
    for registry in contract["registry"]:
        state = registry["name"]
        for mask in contract["loss_masks"]:
            rows.append({"id": f"{state}-{mask:02}", "registry": state, "witness": witness,
                         "timeout_mask": registry["timeout_mask"], "first_loss_mask": mask,
                         "archive_profile": f"{mask:02}-inline", "candidate": 16 + mask.bit_count(),
                         "frozen": registry["expected_selective_contacts"]})
    total = contract["total_proof_loss"]
    if witness == total["witness_omission"]:
        registry = next(row for row in contract["registry"] if row["name"] == total["registry"])
        rows.append({"id": "total-proof-loss", "registry": registry["name"], "witness": witness,
                     "timeout_mask": registry["timeout_mask"], "first_loss_mask": None,
                     "archive_profile": total["archive_profile"], "candidate": contract["oracle"]["total_loss_candidate"],
                     "frozen": registry["expected_selective_contacts"]})
    return rows


def frozen_schedule(shared, projection, binary, folder, row):
    directory = json.loads((folder / "directory.json").read_bytes())
    modern_hits = json.loads((folder / "contact-log.json").read_bytes())["schedule_broadcast"]
    offers = {hit["endpoint"]: hit["offered_json"] for hit in modern_hits}
    broker = shared.Broker(offers, None, False)
    receipts = []

    # The reused helper owns the child capture and phase assertions.
    project = projection.project

    def project_schedule(executable, neutral_directory, _arm, dispatch):
        return project(executable, neutral_directory, "schedule_broadcast", dispatch)

    projection.project = project_schedule
    try:
        outcome = shared.run_frozen(projection, binary, directory, broker, receipts)
        inquiry = outcome["inquiry"]
        assert inquiry["source"] == row["source"] and inquiry["grant"] == row["grant"]
        assert inquiry["registry_lookups"] == 0 and inquiry["attempts"] == list(offers)
        assert broker.contacts == modern_hits and len(receipts) == 2
        shared.write_json(folder / "frozen-schedule.json", outcome)
    finally:
        projection.project = project
        shared.write_json(folder / "frozen-schedule-streams.json", receipts)
        shared.write_json(folder / "frozen-schedule-contacts.json", broker.contacts)
    row["charges"]["frozen_schedule_broadcast"] = len(broker.contacts)
    row["frozen_schedule_invocations"] = len(receipts)


def check_old_profiles(old_archive, output):
    aliases = {f"{state}-{legacy}": f"{state}-{mask:02}" for state in ("complete", "intermittent", "unavailable")
               for legacy, mask in ((0, 0), (2, 5))}
    aliases["total-proof-loss"] = "total-proof-loss"
    count = 0
    with tarfile.open(old_archive) as original:
        for member in original.getmembers():
            profile, _, remaining = member.name.partition("/")
            if profile in aliases and member.isfile():
                assert original.extractfile(member).read() == (output / aliases[profile] / remaining).read_bytes(), member.name
                count += 1
    assert count == 672
    return count


def run(args):
    contract = json.loads((HERE / "contract.json").read_bytes())
    base = args.repo / contract["base_path"]
    for name, key in (("replay.py", "base_replay_sha256"), ("pins.json", "base_pins_sha256"),
                      ("first.tar.gz", "base_first_archive_sha256")):
        assert digest((base / name).read_bytes()) == contract[key]
    spec = importlib.util.spec_from_file_location("shared_broker", base / "replay.py")
    shared = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(shared)
    pins = json.loads((base / "pins.json").read_bytes())
    pins["witness_omission"] = args.witness
    assert digest(args.modern.read_bytes()) == pins["modern_sha256"]
    assert digest(args.frozen.read_bytes()) == pins["frozen_sha256"]
    args.out.mkdir()
    shared.extract_pinned_inputs(args.repo, args.inputs, pins)
    driver = shared.import_file("inline_driver", args.inputs / "h1-inline-relay/replay.py")
    projection = shared.import_file("frozen_projection", args.inputs / "projection.py")
    claims = shared.registry_claims(args.inputs / "registry.jsonl")
    with tarfile.open(args.inputs / "batch.tar.gz") as batch:
        raw_oracle = batch.extractfile(pins["oracle_member"]).read()
    assert digest(raw_oracle) == pins["oracle_sha256"]
    (args.out / "oracle.json").write_bytes(raw_oracle)
    oracle = {row["root"]: row for row in json.loads(raw_oracle)["rows"]}
    widths = {f"public-{kind}-{index}": width for kind, group in pins["widths"].items()
              for index, width in enumerate(group)}
    expected = contract["oracle"]
    assert widths.keys() == oracle.keys() and len(widths) == expected["root_sites"]
    assert sum(widths.values()) == expected["schedule_contacts"]

    observations = []
    inventory = BytesIO(gzip.decompress((args.inputs / "inline.tar.gz").read_bytes()))
    with tarfile.open(fileobj=inventory, mode="r:") as archive:
        for profile in profiles(contract, args.witness):
            roots = []
            for root, width in widths.items():
                folder = args.out / profile["id"] / root
                try:
                    row = shared.rehearse_case(root, width, profile, args, pins, archive, claims,
                                               oracle[root], driver, projection, folder)
                    frozen_schedule(shared, projection, args.frozen, folder, row)
                except Exception as error:
                    raise RuntimeError(f"{args.witness}/{profile['id']}/{root}") from error
                roots.append(row)
            totals = {arm: sum(row["charges"][arm] for row in roots) for arm in roots[0]["charges"]}
            assert totals == {"candidate": profile["candidate"], "frozen_r21": profile["frozen"],
                              "schedule_broadcast": expected["schedule_contacts"],
                              "frozen_schedule_broadcast": expected["schedule_contacts"]}
            observations.append({"profile": profile, "charges": totals, "roots": roots,
                                 "candidate_budget_pass": totals["candidate"] <= expected["budget_cap"]})
    old_matches = check_old_profiles(base / "first.tar.gz", args.out) if args.witness == 1 else 0
    summary = {"witness": args.witness, "old_paths_byte_matches": old_matches, "profiles": observations}
    shared.write_json(args.out / "shard.json", summary)
    print(json.dumps({"witness": args.witness, "profiles": len(observations), "root_cases": len(observations) * len(widths),
                      "old_path_files_byte_identical": old_matches}, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for path in ("repo", "modern", "frozen", "inputs", "out"):
        parser.add_argument("--" + path, type=lambda value: Path(value).resolve(), required=True)
    parser.add_argument("--witness", type=int, choices=(1, 2, 3), required=True)
    run(parser.parse_args())

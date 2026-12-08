"""Run the locked policy paths with ordinary relay loss kept separate from proof loss."""

import argparse
import gzip
from hashlib import sha256
import importlib.util
from io import BytesIO
import json
from pathlib import Path
import subprocess
import tarfile

from faults import fault_offers


HERE = Path(__file__).resolve().parent
DAY80 = {"disposition": "select", "day": 80}
EXPECTED_SOURCES = {"day80": DAY80, "abstain": {"disposition": "abstain_missing"}}


def digest(data):
    return sha256(data).hexdigest()


def build_broker(shared):
    class LocalBroker(shared.Broker):
        def route(self, route):
            response = super().route(route)
            if response["status"] == "unavailable":
                self.contacts[-1]["outcome"] = "timeout"
            return response

        def frozen(self, kind, endpoint):
            if kind == "registry":
                return super().frozen(kind, endpoint)
            assert kind == "schedule"
            response = self.route(endpoint)
            if response["status"] == "unavailable":
                return {"status": "timeout"}
            return {"status": "delivered", "body": response["receipt"]}

    return LocalBroker


def legacy(shared, projection, binary, arm, directory, broker, receipts):
    project = projection.project

    def selected(executable, case, _default, dispatch):
        return project(executable, case, arm, dispatch)

    projection.project = selected
    try:
        return shared.run_frozen(projection, binary, directory, broker, receipts)
    finally:
        projection.project = project


def authoritative_day(receipts, local, tick):
    current = [row for row in (*receipts.values(), local)
               if row["owner"] == "schedule" and row["from"] <= tick < row["until"]]
    revision = max(row["revision"] for row in current)
    (day,) = {row["day"] for row in current if row["revision"] == revision}
    return day


def run_case(shared, driver, projection, broker_class, args, data, variant, folder):
    startup, archived_offers, reference, claim = data
    affected = variant["target"] == reference["root"]
    start = json.loads(startup)
    directory = json.loads(start["directory_json"])
    expected_source = reference["source"]
    offers = archived_offers
    truth = None
    if affected:
        offers, truth = fault_offers(archived_offers, variant["condition"], variant["hidden_update"])
        day = authoritative_day(truth, directory["local"], directory["tick"])
        assert day == variant["expected"]["expected_truth"]
        expected_source = {"disposition": "select", "day": day}
    if claim is not None:
        assert json.loads(claim)["scope_sha256"] == digest(start["directory_json"].encode())
    registry_timeout = claim is not None and bool(variant["timeout_mask"] & (1 << int(reference["root"].rsplit("-", 1)[1])))
    folder.mkdir(parents=True)
    directory_path, trust_path = folder / "directory.json", folder / "trust.json"
    directory_path.write_text(start["directory_json"])
    trust_path.write_text(start["trust_json"])
    arms = ("candidate", "modern_schedule", "frozen_schedule", "frozen_selective")
    brokers = {name: broker_class(offers, claim, registry_timeout) for name in arms}
    phases = {name: [] for name in arms[2:]}
    final = {}
    try:
        final["candidate"], chosen = shared.run_modern(driver, args.modern, "candidate", folder,
                                                        startup, directory_path, trust_path, list(offers), brokers["candidate"])
        final["modern_schedule"], broadcast = shared.run_modern(driver, args.modern, "schedule_broadcast", folder,
                                                                startup, directory_path, trust_path, list(offers), brokers["modern_schedule"])
        assert chosen == broadcast[:len(chosen)]
        for name, operation in (("frozen_schedule", "schedule_broadcast"), ("frozen_selective", "selective")):
            run = legacy(shared, projection, args.frozen, operation, directory, brokers[name], phases[name])
            shared.write_json(folder / f"{name}.json", run)
            final[name] = run["inquiry"]
        assert brokers["frozen_schedule"].contacts == brokers["modern_schedule"].contacts
        assert all(data["grant"] == reference["grant"] for data in final.values())
        if affected:
            expected = variant["expected"]
            expected_contacts = expected["candidate_contacts_by_width"][str(len(offers))] - 15
            assert len(chosen) == expected_contacts
            assert final["candidate"]["relied_on_proof"] == expected["candidate_target_proof"]
            assert final["candidate"]["source"] == EXPECTED_SOURCES[expected["candidate_target_source"]]
            assert final["modern_schedule"]["source"] == EXPECTED_SOURCES[expected["modern_schedule_target_source"]]
            expected_frozen = {"disposition": "select", "day": variant["frozen_target_day"]}
            assert all(final[arm]["source"] == expected_frozen for arm in arms[2:])
            for arm in arms[:3]:
                assert sum(hit["outcome"] == "timeout" for hit in brokers[arm].contacts) == expected["timeouts"]
            checks = final["candidate"]["checks"]
            if expected["candidate_target_proof"]:
                assert [check["witness"] for check in checks] == [2, 3]
                assert all(check["verified"] and check["route"] == list(offers)[2] for check in checks)
            else:
                assert checks == []
        else:
            assert all(data["source"] == expected_source for data in final.values())
    finally:
        shared.write_json(folder / "frozen-child-streams.json", phases)
        shared.write_json(folder / "contacts.json", {arm: broker.contacts for arm, broker in brokers.items()})
        shared.write_json(folder / "commands.json", {
            "modern_argv_tails": [[shared.DELIVERY, arm, digest(directory_path.read_bytes()), digest(trust_path.read_bytes())]
                                  for arm in ("candidate", "schedule_broadcast")],
            "frozen_argv_tail": ["run", "case.json"],
        })
    return {"root": reference["root"], "ground_truth": expected_source,
            "sources": {name: data["source"] for name, data in final.items()},
            "contacts": {name: len(broker.contacts) for name, broker in brokers.items()},
            "ordinary_timeouts": {name: sum(hit["kind"] == "schedule" and hit["outcome"] == "timeout" for hit in broker.contacts)
                                  for name, broker in brokers.items()},
            "candidate_proof_used": final["candidate"]["relied_on_proof"], "truth_receipts": truth}


def byte_equal_worlds(output, roots):
    result = {}
    for root in roots:
        before = output / f"two_timeouts-unavailable-{root}"
        alternate = output / f"hidden_newer-unavailable-{root}"
        assert (before / "truth-overlay.json").read_bytes() != (alternate / "truth-overlay.json").read_bytes()
        files = sorted(path.relative_to(before) for path in (before / "cases").rglob("*") if path.is_file())
        assert files == sorted(path.relative_to(alternate) for path in (alternate / "cases").rglob("*") if path.is_file())
        assert all((before / path).read_bytes() == (alternate / path).read_bytes() for path in files)
        result[root] = len(files)
    return result


def run(args):
    study = json.loads((HERE / "oracle.json").read_bytes())
    pins = json.loads((HERE / "pins.json").read_bytes())
    base = args.repo / pins["base_path"]
    for name, key in (("replay.py", "base_replay_sha256"), ("pins.json", "base_pins_sha256")):
        assert digest((base / name).read_bytes()) == pins[key]
    base_pins = json.loads((base / "pins.json").read_bytes())
    for name, key in (("stream.rs", "candidate_stream_source_sha256"), ("resilient.rs", "candidate_inquiry_source_sha256")):
        raw = subprocess.run(["git", "-C", str(args.repo), "show", f"{base_pins['modern_source']}:docs/research/r2/src/{name}"],
                             check=True, capture_output=True, timeout=10).stdout
        assert digest(raw) == pins[key]
    assert digest(args.modern.read_bytes()) == base_pins["modern_sha256"]
    assert digest(args.frozen.read_bytes()) == base_pins["frozen_sha256"]
    spec = importlib.util.spec_from_file_location("shared_broker", base / "replay.py")
    shared = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(shared)
    args.out.mkdir()
    shared.extract_pinned_inputs(args.repo, args.inputs, base_pins)
    driver = shared.import_file("inline_driver", args.inputs / "h1-inline-relay/replay.py")
    projection = shared.import_file("frozen_projection", args.inputs / "projection.py")
    claims = shared.registry_claims(args.inputs / "registry.jsonl")
    with tarfile.open(args.inputs / "batch.tar.gz") as batch:
        raw = batch.extractfile(base_pins["oracle_member"]).read()
    assert digest(raw) == base_pins["oracle_sha256"]
    (args.out / "ordinary-oracle.json").write_bytes(raw)

    inventory = BytesIO(gzip.decompress((args.inputs / "inline.tar.gz").read_bytes()))
    with tarfile.open(fileobj=inventory, mode="r:") as archive:
        observations = [(*shared.fixture(archive, 1, "00-inline", row["root"]), row, claims.get(row["root"]))
                        for row in json.loads(raw)["rows"]]
    assert len(observations) == 12 and sum(len(offer) for _, offer, _, _ in observations) == study["retained_schedule_cost"]
    broker = build_broker(shared)
    profiles = []
    for root, width in study["fault_roots"].items():
        for condition, expected in study["conditions"].items():
            states = study["registry"] if expected["registry_cross"] else ["unavailable"]
            for state in states:
                registry = study["registry"][state]
                tag = f"{condition}-{state}-{root}"
                folder = args.out / tag
                variant = {"target": root, "condition": condition, "timeout_mask": registry["timeout_mask"],
                           "hidden_update": study["hidden_truth_receipt_update"], "expected": expected,
                           "frozen_target_day": study["frozen_target_source"]}
                rows = []
                for data in observations:
                    try:
                        rows.append(run_case(shared, driver, projection, broker, args, data, variant,
                                             folder / "cases" / data[2]["root"]))
                    except Exception as error:
                        raise RuntimeError(f"{tag}/{data[2]['root']}") from error
                target = next(row for row in rows if row["root"] == root)
                shared.write_json(folder / "truth-overlay.json", {"target": root, "receipts": target.pop("truth_receipts"),
                                                                "ground_truth": target["ground_truth"]})
                contacts = {name: sum(row["contacts"][name] for row in rows) for name in target["contacts"]}
                assert contacts == {"candidate": expected["candidate_contacts_by_width"][str(width)],
                                    "modern_schedule": study["retained_schedule_cost"],
                                    "frozen_schedule": study["retained_schedule_cost"],
                                    "frozen_selective": registry["frozen_selective"]}
                exact = {name: sum(row["sources"][name] == row["ground_truth"] for row in rows) for name in contacts}
                profiles.append({"id": tag, "target": root, "width": width, "condition": condition, "registry": state,
                                 "contacts": contacts, "source_exact_out_of_12": exact,
                                 "candidate_budget_pass": contacts["candidate"] <= study["budget_cap"], "affected": target})
    assert len(profiles) == 16
    equality = byte_equal_worlds(args.out, study["fault_roots"])
    summary = {"scope": study["scope"], "primary_profiles_credited": study["primary_profiles_credited"],
               "budget_cap": study["budget_cap"], "paired_world_identical_observed_files": equality, "profiles": profiles}
    shared.write_json(args.out / "summary.json", summary)
    print(json.dumps({"profiles": len(profiles), "equal_world_files": equality, "primary_profiles_credited": 0}, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for path in ("repo", "modern", "frozen", "inputs", "out"):
        parser.add_argument("--" + path, type=lambda value: Path(value).resolve(), required=True)
    run(parser.parse_args())

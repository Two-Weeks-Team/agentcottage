"""Replay three policy paths on the same disclosed synthetic broker offers."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import subprocess
import tarfile
from types import SimpleNamespace


HERE = Path(__file__).resolve().parent
DELIVERY = "run-resilient-pinned-stream-development"


def digest(data):
    return sha256(data).hexdigest()


def write_json(path, value):
    path.write_text(json.dumps(value, sort_keys=True, indent=2) + "\n", encoding="utf-8")


def extract_pinned_inputs(repo, folder, pins):
    for name, pin in pins["inputs"].items():
        data = subprocess.run(
            ["git", "-C", str(repo), "show", pin["object"]],
            check=True, capture_output=True, timeout=15,
        ).stdout
        assert digest(data) == pin["sha256"], name
        path = folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)


def import_file(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def registry_claims(path):
    claims = {}
    for line in path.read_bytes().splitlines():
        row = json.loads(line)
        if not row["label"].endswith("-canonical"):
            continue
        assert row["exit"] == 0 and not row["stderr"]
        frame = json.loads(row["stdin"])
        coverage = json.loads(frame["reply"]["claim_json"])
        accepted = json.loads(row["stdout"])
        assert coverage == accepted["registry_coverage"]
        root = coverage["case_id"]
        assert row["label"] == root + "-canonical" and root not in claims
        claims[root] = row["stdin"]
    assert len(claims) == 4
    return claims


def fixture(archive, witness, profile, root):
    source = f"{witness}/{profile}/{root}-broadcast.json"
    transcript = json.load(archive.extractfile(source))
    assert transcript["exit"] == 0 and not transcript["stderr"]
    routes = {}
    for sequence, turn in enumerate(transcript["turns"], 1):
        request = json.loads(turn["request"])
        reply = json.loads(turn["reply"])
        route = request["route"]
        assert route not in routes and route == reply["route"]
        assert request["sequence"] == reply["sequence"] == sequence
        assert reply["response"].keys() == {"status", "receipt", "attachments"}
        assert reply["response"]["status"] == "delivered"
        routes[route] = turn["reply"]
    return transcript["startup"], routes


class Broker:
    def __init__(self, routes, claim, timeout):
        self.routes = routes
        self.claim = claim
        self.timeout = timeout
        self.contacts = []

    def route(self, route):
        raw = self.routes[route]
        response = json.loads(raw)["response"]
        self.contacts.append({"kind": "schedule", "endpoint": route, "outcome": response["status"],
                              "offered_json": raw, "offered_sha256": digest(raw.encode())})
        return response

    def frozen(self, kind, endpoint):
        if kind == "schedule":
            response = self.route(endpoint)
            return {"status": response["status"], "body": response["receipt"]}
        assert kind == endpoint == "registry" and self.claim is not None
        contact = {"kind": kind, "endpoint": endpoint, "outcome": "timeout"}
        self.contacts.append(contact)
        if self.timeout:
            return {"status": "timeout"}
        claim_json = json.loads(self.claim)["reply"]["claim_json"]
        contact.update(outcome="delivered", offered_json=self.claim,
                       offered_sha256=digest(self.claim.encode()), claim_sha256=digest(claim_json.encode()))
        return {"status": "delivered", "body": json.loads(claim_json)}


def run_modern(driver, binary, arm, folder, startup, directory, trust, wanted, broker):
    end, turns = driver.exercise(
        binary, startup.encode(), folder / (arm + ".json"), arm, directory, trust, wanted,
        lambda sequence, remaining: (broker.route(wanted[sequence - 1]), None),
    )
    assert [turn["reply"] for turn in turns] == [hit["offered_json"] for hit in broker.contacts]
    return end, turns


def run_frozen(projection, binary, directory, broker, receipts):
    def run(argv, **kwargs):
        raw = (Path(kwargs["cwd"]) / "case.json").read_bytes()
        result = subprocess.run(argv, **kwargs)
        receipts.append({"argv_tail": argv[1:], "exit": result.returncode, "input_json": raw.decode(),
                         "stderr": result.stderr.decode(), "stdout": result.stdout.decode()})
        return result

    projection.subprocess = SimpleNamespace(run=run, TimeoutExpired=subprocess.TimeoutExpired)
    outcome = projection.project(binary, directory, "selective", broker.frozen)
    assert outcome["error"] is None and outcome["inquiry"] is not None, outcome
    phases = outcome["phases"]
    for stage, observed in zip(phases, receipts, strict=True):
        assert observed["argv_tail"] == ["run", "case.json"] and stage["exit"] == observed["exit"] == 0
        assert not observed["stderr"] and stage["input_sha256"] == digest(observed["input_json"].encode())
        assert json.loads(observed["input_json"])["rows"] == [stage["input"]]
    assert all(route["receipt"] is None for route in phases[0]["input"]["routes"])
    assert phases[0]["input"]["coverage"] is None
    for request, hit in zip(outcome["requests"], broker.contacts, strict=True):
        assert all(request[field] == hit[field] for field in ("kind", "endpoint", "outcome"))
    return outcome


def rehearse_case(root, width, profile, args, pins, archive, claims, oracle, driver, projection, folder):
    witness = pins["witness_omission"]
    startup, replies = fixture(archive, witness, profile["archive_profile"], root)
    reference, ordinary = fixture(archive, witness, "00-inline", root)
    assert reference == startup and list(ordinary) == list(replies)
    start = json.loads(startup)
    assert start.keys() == {"schema", "directory_json", "trust_json"}
    directory_data = start["directory_json"].encode()
    directory = json.loads(directory_data)
    routes = [route["id"] for route in directory["routes"]]
    assert directory["id"] == root and directory["target"] == oracle["target"]
    assert all(route["granted"] and route["reachable"] and route["scope"] == "schedule"
               for route in directory["routes"])
    assert list(replies) == routes and len(routes) == width
    claim = claims.get(root)
    assert (claim is not None) == ("closure" in root)
    timeout = False
    carrier = None
    if claim is not None:
        frame = json.loads(claim)
        assert frame["scope_sha256"] == digest(directory_data)
        assert json.loads(frame["reply"]["claim_json"])["route_ids"] == routes
        bit = 1 << int(root.rsplit("-", 1)[1])
        timeout = bool(profile["timeout_mask"] & bit)
        if profile["first_loss_mask"] is not None:
            carrier = 1 + int(bool(profile["first_loss_mask"] & bit))
    kept_witnesses = [role for role in (1, 2, 3) if role != witness]
    for ordinal, route in enumerate(routes, 1):
        raw = json.loads(replies[route])
        roles = [attachment["witness"] for attachment in raw["response"].pop("attachments")]
        earlier = json.loads(ordinary[route])
        earlier["response"].pop("attachments")
        assert raw == earlier
        assert roles == (kept_witnesses if ordinal == carrier else [])

    folder.mkdir(parents=True)
    directory_path, trust_path = folder / "directory.json", folder / "trust.json"
    directory_path.write_bytes(directory_data)
    trust = start["trust_json"].encode()
    assert trust == archive.extractfile(f"{witness}/trust.json").read()
    trust_path.write_bytes(trust)
    brokers = {arm: Broker(replies, claim, timeout) for arm in (*driver.ARMS, "frozen_r21")}
    receipts = []
    try:
        candidate, chosen = run_modern(driver, args.modern, "candidate", folder, startup, directory_path,
                                       trust_path, routes, brokers["candidate"])
        broadcast, all_turns = run_modern(driver, args.modern, "schedule_broadcast", folder, startup,
                                         directory_path, trust_path, routes, brokers["schedule_broadcast"])
        assert chosen == all_turns[:len(chosen)] and len(all_turns) == width
        assert len(chosen) == (width if carrier is None else carrier)
        assert candidate["relied_on_proof"] == (carrier is not None)
        checks = candidate["checks"]
        assert all(row["verified"] for row in checks)
        assert [row["witness"] for row in checks] == (kept_witnesses if carrier is not None else [])
        assert not broadcast["relied_on_proof"]
        assert candidate["case_id"] == broadcast["case_id"] == root

        frozen = run_frozen(projection, args.frozen, directory, brokers["frozen_r21"], receipts)
        write_json(folder / "frozen_r21.json", frozen)
        for end in (candidate, broadcast, frozen["inquiry"]):
            assert end["source"] == oracle["source"] and end["grant"] == oracle["grant"], end
        frozen_hits = brokers["frozen_r21"].contacts
        legacy_routes = [hit["endpoint"] for hit in frozen_hits if hit["kind"] == "schedule"]
        assert legacy_routes == (routes if claim is None or timeout else [])
        assert frozen["inquiry"]["registry_lookups"] == int(claim is not None)
        assert [hit["kind"] for hit in frozen_hits] == (["registry"] if claim is not None else []) + [
            "schedule"] * len(legacy_routes)
    finally:
        write_json(folder / "contact-log.json", {arm: broker.contacts for arm, broker in brokers.items()})
        write_json(folder / "frozen-child-streams.json", receipts)

    write_json(folder / "commands.json", {
        "modern_argv_tails": [[DELIVERY, arm, digest(directory_data), digest(trust)] for arm in driver.ARMS],
        "frozen_argv_tail": ["run", "case.json"],
        "frozen_invocations": len(receipts),
    })
    return {"root": root, "source": oracle["source"], "grant": oracle["grant"],
            "directory_sha256": digest(directory_data), "candidate_carrier": carrier,
            "charges": {arm: len(broker.contacts) for arm, broker in brokers.items()},
            "frozen_registry_timeout": timeout, "frozen_invocations": len(receipts)}


def replay(args):
    pins = json.loads((HERE / "pins.json").read_bytes())
    assert digest(args.modern.read_bytes()) == pins["modern_sha256"]
    assert digest(args.frozen.read_bytes()) == pins["frozen_sha256"]
    args.out.mkdir()
    extract_pinned_inputs(args.repo, args.inputs, pins)
    driver = import_file("inline_driver", args.inputs / "h1-inline-relay/replay.py")
    projection = import_file("frozen_projection", args.inputs / "projection.py")
    claims = registry_claims(args.inputs / "registry.jsonl")
    with tarfile.open(args.inputs / "batch.tar.gz") as batch:
        raw = batch.extractfile(pins["oracle_member"]).read()
    assert digest(raw) == pins["oracle_sha256"]
    (args.out / "oracle.json").write_bytes(raw)
    oracle = {row["root"]: row for row in json.loads(raw)["rows"]}
    roots = {f"public-{kind}-{index}": width for kind, widths in pins["widths"].items()
             for index, width in enumerate(widths)}
    baseline, cap = pins["broadcast_contacts"], pins["budget_cap"]
    assert roots.keys() == oracle.keys() and sum(roots.values()) == baseline
    assert len(roots) == 12 and cap == (baseline * 70) // 100

    summaries = []
    with tarfile.open(args.inputs / "inline.tar.gz") as archive:
        for profile in pins["profiles"]:
            rows = []
            for root, width in roots.items():
                try:
                    rows.append(rehearse_case(root, width, profile, args, pins, archive, claims, oracle[root],
                                               driver, projection, args.out / profile["id"] / root))
                except Exception as error:
                    raise RuntimeError(f"{profile['id']}/{root}") from error
            totals = {arm: sum(row["charges"][arm] for row in rows) for arm in (*driver.ARMS, "frozen_r21")}
            assert totals == {"candidate": profile["candidate"], "schedule_broadcast": baseline,
                              "frozen_r21": profile["frozen"]}, (profile["id"], totals)
            extra = totals["candidate"] + pins["hypothetical_extra_candidate_charge"]
            summaries.append({"profile": profile, "rows": rows, "source_and_grant_exact_per_arm": len(rows),
                              "charges": totals, "candidate_budget_pass": totals["candidate"] <= cap,
                              "frozen_budget_pass": totals["frozen_r21"] <= cap,
                              "arithmetic_one_extra_candidate_charge": extra,
                              "arithmetic_one_extra_budget_pass": extra <= cap})
    summary = {"schema": "agentcottage.stage1.shared-development-broker.result.v1",
               "scope": "disclosed_synthetic_three_policy_paths", "primary_profiles_credited": 0,
               "modern_sha256": pins["modern_sha256"], "frozen_sha256": pins["frozen_sha256"],
               "oracle_sha256": pins["oracle_sha256"], "route_units_per_profile": baseline,
               "budget_cap": cap, "modeled_extra_addressed_preparation": 0,
               "roots_per_profile": len(roots), "three_arm_source_and_grant_decisions": 3 * len(roots) * len(summaries),
               "frozen_invocations": sum(row["frozen_invocations"] for s in summaries for row in s["rows"]),
               "profiles": summaries}
    write_json(args.out / "summary.json", summary)
    print(json.dumps({k: v for k, v in summary.items() if k != "profiles"}, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("--repo", "--modern", "--frozen", "--inputs", "--out"):
        parser.add_argument(option, type=lambda path: Path(path).resolve(), required=True)
    replay(parser.parse_args())

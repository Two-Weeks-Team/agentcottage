"""Run fixed public source pairs on real pinned inquiry and fixture processes."""

import argparse
import copy
import hashlib
import importlib.util
import json
import shutil
import tempfile
from pathlib import Path

SOURCE = Path("docs/research/development/h2-effects/rehearse.py")
ARMS = ("schedule_broadcast", "unversioned_schedule")


def load_effect_harness():
    spec = importlib.util.spec_from_file_location("shared_effect_fixture", SOURCE)
    harness = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(harness)
    return harness


def json_bytes(value):
    return (json.dumps(value, sort_keys=True, indent=2) + "\n").encode("utf-8")


def digest(value):
    return hashlib.sha256(value).hexdigest()


def scenarios(template, broker):
    plans = [
        ("newer-before-last", {"disposition": "select", "day": 81}),
        ("newer-last", {"disposition": "select", "day": 81}),
        ("top-revision-conflict", {"disposition": "hold_conflict"}),
        ("expired", {"disposition": "hold_stale"}),
        ("incomplete", {"disposition": "abstain_missing"}),
    ]
    for pair, oracle in plans:
        case = copy.deepcopy(template)
        case.update(id="h2-paired-" + pair, root="h2-root-" + pair,
                    local_closure=False, registry_granted=False)
        if pair in ("newer-before-last", "top-revision-conflict"):
            case["routes"][2]["receipt"].update(revision=2, day=81)
        if pair == "newer-last":
            case["routes"][3]["receipt"].update(revision=2, day=81)
        if pair == "top-revision-conflict":
            case["routes"][3]["receipt"].update(revision=2)
        if pair == "expired":
            for receipt in [case["local"], *[route["receipt"] for route in case["routes"]]]:
                receipt["until"] = case["tick"]
        replies = broker.route_replies(case, {})
        if pair == "incomplete":
            replies["normal-3"] = {"status": "unavailable"}
        yield pair, case, oracle, replies


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    effects = load_effect_harness()
    broker = effects.broker
    template = json.loads((effects.SIGNED / "signed.fixture.json").read_bytes())["rows"][0]["case"]
    trust = (effects.SIGNED / "trust.fixture.json").read_bytes()
    trust_hash = digest(trust)
    plan, labels, records, captures = [], [], [], []
    args.output.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="agentcottage-h2-paired-source.") as temp:
        root = Path(temp).resolve()
        (root / "candidate").mkdir()
        (root / "broker-private").mkdir()
        binary = root / "runner"
        shutil.copy2(args.binary.resolve(), binary)
        sandbox = broker.child_sandbox(root, binary)[:-1]
        for pair, case, expected, replies in scenarios(template, broker):
            reply_file = root / "broker-private" / pair
            reply_bytes = json_bytes(replies)
            reply_file.write_bytes(reply_bytes)
            public_directory = broker.startup(case, trust, ARMS[0])["directory"]
            directory = json_bytes(public_directory)
            pins = {"directory": digest(directory), "trust": trust_hash}
            reply_digest = digest(reply_bytes)
            route_order = [route["id"] for route in case["routes"]]
            plan.append({
                "pair": pair, "case": case["id"], "source": expected, "route_order": route_order,
                "launcher_pins": pins, "reply_fixture_sha256": reply_digest,
            })
            wire = {
                "schema": "agentcottage.h1.pinned-stream-development.v1",
                "directory_json": directory.decode("utf-8"),
                "trust_json": trust.decode("utf-8"),
            }
            for arm in ARMS:
                command = [*sandbox, "run-resilient-pinned-stream-development",
                           arm, pins["directory"], pins["trust"]]
                launcher = {"arm": arm, "directory": public_directory}
                seen = broker.transact(command, root / "candidate", launcher, reply_file, wire_start=wire)
                assert seen["exit"] == 0 and not seen["stderr"]
                assert "missing_reply_routes" not in seen
                terminal = seen["finished"]
                inquiry = {"case": terminal["case_id"], "source": terminal["source"], "grant": terminal["grant"]}
                run = pair + "--" + arm
                label, record, _ = effects.run_trial(root, run, inquiry, expected, "granted", "none", "correct")
                labels.append(label)
                records.append(record)
                captures.append({
                    "pair": pair, "arm": arm, "run": run, "launcher_pins": pins,
                    "reply_fixture_sha256": digest(reply_file.read_bytes()), "stream": seen,
                })

    artifacts = {
        "plan.json": {"scope": "public_five_pair_source_ablation", "pairs": plan},
        "records.json": {"schema": "agentcottage.h2.effect-development-records.v1", "rows": records},
        "oracle.json": {"schema": "agentcottage.h2.effect-development-oracle.v2", "rows": labels},
        "captures.json": {"plan_sha256": digest(json_bytes({"scope": "public_five_pair_source_ablation", "pairs": plan})),
                          "sessions": captures},
    }
    for name, artifact in artifacts.items():
        (args.output / name).write_bytes(json_bytes(artifact))


if __name__ == "__main__":
    main()

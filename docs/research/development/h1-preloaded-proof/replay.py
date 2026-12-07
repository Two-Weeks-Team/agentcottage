"""Replay the public paired H1 proof availability and accounting test."""

import json
from pathlib import Path
import shutil
import sys
import tempfile

LEDGER = Path("docs/research/development/h1-stream-ledger")
sys.path.insert(0, str(LEDGER))
from fixtures import cohort, encoded, sha, signed_inputs
from rehearse import ARMS, account_inputs, audit, load_broker


def capture(sandbox, broker, work, cases, trust, attachments, mask, condition):
    seed_root, foreign_root, *_ = attachments
    closure_index = 0
    for case, expected in cases:
        root = case["root"]
        preload = []
        if root == seed_root:
            preload = {
                "available": attachments[seed_root],
                "absent": [],
                "cross_root": attachments[foreign_root],
            }[condition]
        relays = {}
        if case["local_closure"]:
            carriage = int(bool(mask & (1 << closure_index)))
            relays[case["routes"][carriage]["id"]] = attachments[root]
            closure_index += 1
        reply_file = work / "broker-private" / "replies.json"
        reply_file.write_bytes(encoded(broker.route_replies(case, relays)))
        for arm in ARMS:
            startup = broker.startup(case, trust, arm)
            directory = encoded(startup["directory"])
            preloaded = encoded(preload)
            pins = [sha(directory), sha(trust), sha(preloaded)]
            frame = {
                "schema": "agentcottage.h1.preloaded-stream-development.v1",
                "directory_json": directory.decode(),
                "trust_json": trust.decode(),
                "preloaded_json": preloaded.decode(),
            }
            command = [*sandbox, "run-resilient-preloaded-stream-development", arm, *pins]
            trace = broker.transact(
                command, work / "candidate", startup, reply_file, wire_start=frame
            )
            assert trace["exit"] == 0 and not trace["stderr"], (root, trace)
            assert "missing_reply_routes" not in trace
            frame = trace["finished"]
            assert frame["case_id"] == case["id"] and frame["grant"] == "granted", (root, frame)
            assert frame["source"] == expected, (root, frame)
            relied_on_preload = arm == "candidate" and root == seed_root and condition == "available"
            if relied_on_preload:
                assert frame["preloaded_checks"] == [
                    {"witness": vote["witness"], "verified": True} for vote in preload
                ]
                assert frame["relied_on_proof"] and not trace["contacts"]
            elif arm == "candidate" and root == seed_root and condition == "cross_root":
                assert frame["preloaded_checks"] == [
                    {"witness": vote["witness"], "verified": False} for vote in preload
                ]
                assert len(trace["contacts"]) == 1 + (mask & 1)
            else:
                assert frame["preloaded_checks"] == []
            yield {
                "arm": arm, "root": root, "oracle": expected,
                "pins": pins, "replies_sha256": sha(reply_file.read_bytes()), "trace": trace,
            }


def main():
    binary = Path(sys.argv[1]).resolve()
    role = int(sys.argv[2])
    out = Path(sys.argv[3]) / f"role-{role}"
    out.mkdir(parents=True)
    broker = load_broker()
    cases = cohort()
    trust, attachments = signed_inputs(cases, role)
    upstream = json.loads((LEDGER / "upstream.fixture.json").read_bytes())["requests"][:2]
    (out / "inputs.json").write_bytes(encoded({
        "cases": cases, "trust": json.loads(trust), "attachments": attachments, "assigned": upstream,
    }))
    with tempfile.TemporaryDirectory(prefix="agentcottage-h1-preload.") as temp:
        work = Path(temp).resolve()
        (work / "candidate").mkdir()
        (work / "broker-private").mkdir()
        runner = work / "runner"
        shutil.copy2(binary, runner)
        sandbox = broker.child_sandbox(work, runner)[:-1]
        with (out / "captures.jsonl").open("wb") as captures, (out / "profiles.jsonl").open("wb") as profiles:
            for mask in range(16):
                for condition in ("available", "absent", "cross_root"):
                    captured = list(capture(sandbox, broker, work, cases, trust, attachments, mask, condition))
                    captures.write(encoded({"mask": mask, "preload": condition, "sessions": captured}))
                    expected = 16 + mask.bit_count()
                    if condition == "available":
                        expected -= 1 + (mask & 1)
                    for extra in range(len(upstream) + 1):
                        profile = f"role-{role}-{mask:04b}-{condition}-extra-{extra}"
                        account = account_inputs(profile, cases, captured, upstream[:extra])
                        result = audit(runner, work, account)
                        assert result.returncode == 0 and not result.stderr, result.stderr
                        audit_result = json.loads(result.stdout)
                        report = audit_result["report"]
                        candidate = report["arms"]["candidate"]["standalone_contacts"]
                        broadcast = report["arms"]["schedule_broadcast"]["standalone_contacts"]
                        assert (candidate, broadcast) == (expected + extra, 26)
                        margin = report["candidate_contact_margin_met"]
                        assert margin is (candidate * 10 <= broadcast * 7)
                        profiles.write(encoded({
                            "erased_witness": role, "mask": mask, "preload": condition,
                            "extra": extra, "candidate": candidate, "broadcast": broadcast,
                            "candidate_source_exact": 12, "broadcast_source_exact": 12,
                            "margin": margin, "audit": audit_result,
                        }))


if __name__ == "__main__":
    main()

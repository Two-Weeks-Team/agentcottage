"""Prepare the shared public H1/H2 assignment and its disposable effect capture."""

import hashlib
import importlib.util
import json
from pathlib import Path
import sys
import tarfile
import tempfile

STUDY = Path("docs/research/development")
CAPTURE = STUDY / "h1-capture-admission/first.tar.gz"


def module(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


def encoded(value):
    return (json.dumps(value, separators=(",", ":"), sort_keys=True) + "\n").encode()


def pin(data):
    return hashlib.sha256(data).hexdigest()


def source_cell():
    with tarfile.open(CAPTURE) as archive:
        files = {entry.name.removeprefix("./"): entry for entry in archive if entry.isfile()}
        return {
            part: json.load(archive.extractfile(files[f"mask-6-acquire/{part}.json"]))
            for part in ("policy", "meter", "allocation", "basis", "capture")
        }


def main():
    out = Path(sys.argv[1]).resolve()
    out.mkdir(parents=True)
    h1 = source_cell()
    cell = h1["capture"]["cell_json"]
    broker = json.loads(cell)
    assert len(broker["sessions"]) == 24
    assignment = []
    sessions = {}
    for session in broker["sessions"]:
        arm, root = session["arm"], session["root"]
        terminal = session["trace"]["finished"]
        assert terminal["case_id"] == root
        assert session["trace"]["exit"] == 0 and not session["trace"]["stderr"]
        run = f"linked-{arm}-{root}"
        scope = {"case": terminal["case_id"], "run": run, "target": f"fixture-target:{run}"}
        assert (arm, root) not in sessions
        sessions[(arm, root)] = session
        assignment.append({"arm": arm, "root": root, "scope": scope})

    plan = {
        "schema": "agentcottage.h1h2.linked-development-plan.v1",
        "profile": h1["policy"]["profile"],
        "rows": assignment,
    }
    plan_path = out / "plan.json"
    plan_path.write_bytes(encoded(plan))
    plan_pin = pin(plan_path.read_bytes())

    effect = module(STUDY / "h2-effects/rehearse.py", "linked_effect_fixture")
    audit = module(STUDY / "h2-unresolved-audit/replay.py", "linked_audit_fixture")
    records, labels, captures, origins = [], [], [], []
    with tempfile.TemporaryDirectory(prefix="agentcottage-linked-targets.") as directory:
        target_root = Path(directory)
        for row in plan["rows"]:
            arm, root, scope = row["arm"], row["root"], row["scope"]
            session = sessions[(arm, root)]
            terminal = session["trace"]["finished"]
            inquiry = {"case": scope["case"], "source": terminal["source"], "grant": terminal["grant"]}
            origin = {
                "arm": arm, "root": root, "scope": scope, "cell_sha256": pin(cell.encode()),
            }
            origins.append(origin)
            first = root == "fixed-ordinary-1"
            fault = "store_previous_day" if first and arm == "candidate" else "none"
            fail = first and arm == "schedule_broadcast"
            record, receipts = audit.record_target(
                effect, target_root, scope["case"], scope["run"], inquiry, fault, fail
            )
            assert record["authority"]["scope"] == scope
            assert record["inquiry"]["source"] == session["oracle"]
            records.append(record)
            labels.append({
                "scope": scope, "source": session["oracle"], "final_grant": "granted",
                "expect_scoped_runtime_observation": True,
            })
            captured = {
                "scope": scope, "authority": record["authority"],
                "inquiry_terminal_json": encoded(terminal).decode(),
                "execution": receipts["execution"], "runtime": receipts["runtime"],
                "audit": {
                    "reader": "independent",
                    "unresolved_reason": "observation_failed" if fail else None,
                    "receipt_json": encoded(receipts["audit"]).decode(),
                },
            }
            captures.append(captured)
    admitted_effect = {
        "records": {"schema": "agentcottage.h2.effect-development-records.v3", "rows": records},
        "oracle": {"schema": "agentcottage.h2.effect-development-oracle.v2", "rows": labels},
        "capture": {"schema": "agentcottage.h2.effect-capture-development.v1", "rows": captures},
    }
    assert len(records) == 24
    starts = sum(row["execution"]["started"] for row in records)
    unresolved = sum(row["audit_readback"]["status"] == "unresolved" for row in records)
    assert (starts, unresolved) == (16, 1)
    (out / "observations.json").write_bytes(encoded({
        "schema": "agentcottage.h1h2.linked-development-observations.v1",
        "plan_sha256": plan_pin, "h1": h1, "h2": admitted_effect, "origins": origins,
    }))
    print(json.dumps({"assigned": len(records), "starts": starts, "unresolved": unresolved}, sort_keys=True))


if __name__ == "__main__":
    main()

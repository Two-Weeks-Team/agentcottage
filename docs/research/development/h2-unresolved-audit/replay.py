"""Exercise observed writes, verified absence and a failed H2 audit."""

from copy import deepcopy
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

STUDY = Path("docs/research/development")


def encoded(obj):
    return (json.dumps(obj, separators=(",", ":"), sort_keys=True) + "\n").encode()


def pin(data):
    return hashlib.sha256(data).hexdigest()


def receipt(process):
    return {"exit": process.returncode, "stdout": process.stdout, "stderr": process.stderr}


def inquire(effects, launch, case, arm, trust, replies, preload, out):
    broker = effects.broker
    start = broker.startup(case, trust, arm)
    public, attachments = encoded(start["directory"]), encoded(preload)
    frame = {
        "schema": "agentcottage.h1.preloaded-stream-development.v1",
        "directory_json": public.decode(), "trust_json": trust.decode(),
        "preloaded_json": attachments.decode(),
    }
    pins = [pin(public), pin(trust), pin(attachments)]
    responses = encoded(replies)
    out.write_bytes(responses)
    record = broker.transact(
        [*launch, "run-resilient-preloaded-stream-development", arm, *pins],
        out.parent.parent / "candidate", start, out, wire_start=frame,
    )
    assert record["exit"] == 0 and not record["stderr"]
    assert "missing_reply_routes" not in record
    final = record["finished"]
    assert final["attempts"] == [contact["route"] for contact in record["contacts"]]
    assert final["grant"] == "granted"
    assert final["case_id"] == case["id"]
    return {
        "case": final["case_id"], "source": final["source"], "grant": final["grant"],
    }, {"arm": arm, "pins": pins, "response_sha256": pin(responses), "trace": record}


def record_target(effects, root, case, run, inquiry, fault, fail_audit):
    directory, scope = effects.target(root, case, run)
    authority = {"scope": scope, "action": effects.action("granted")}
    execution = effects.role("execute", directory, {
        "authority": authority, "inquiry": inquiry, "fixture_fault": fault,
    })
    runtime = effects.role("observe", directory)
    audit_directory = directory
    if fail_audit:
        # A failed target mount is modeled by a separate unmarked empty directory.
        audit_directory = root / "unavailable-audit-view"
        audit_directory.mkdir()
    audit = effects.role("observe", audit_directory)
    attempts = {
        "execution": receipt(execution),
        "runtime": receipt(runtime),
        "audit": receipt(audit),
    }
    assert execution.returncode == runtime.returncode == 0
    assert not execution.stderr and not runtime.stderr
    if fail_audit:
        assert audit.returncode == 2 and not audit.stdout
        assert audit.stderr.strip() == "fixture operation refused or unavailable"
        audit_record = {
            "status": "unresolved", "scope": scope, "reader": "independent",
            "reason": "observation_failed", "attempt_ref": pin(encoded(attempts["audit"])),
        }
    else:
        assert audit.returncode == 0 and not audit.stderr
        reading = json.loads(audit.stdout)
        audit_record = {
            "status": "verified_write" if reading["bytes"] is not None else "verified_absence",
            "reading": reading,
        }
    return {
        "authority": authority, "inquiry": inquiry, "execution": json.loads(execution.stdout),
        "runtime_observation": json.loads(runtime.stdout), "audit_readback": audit_record,
    }, attempts


def score(binary, directory, records, labels, expected_exit, failure=None):
    directory.mkdir()
    args = [str(binary), "score-h2-effect-development-v3"]
    for name, value in (
        ("records", {"schema": "agentcottage.h2.effect-development-records.v3", "rows": records}),
        ("oracle", {"schema": "agentcottage.h2.effect-development-oracle.v2", "rows": labels}),
    ):
        file = directory / f"{name}.json"
        data = encoded(value)
        file.write_bytes(data)
        args.extend((str(file), pin(data)))
    result = subprocess.run(args, text=True, capture_output=True, timeout=5, check=False)
    assert result.returncode == expected_exit, (directory.name, result.stderr)
    (directory / "stdout.json").write_text(result.stdout)
    (directory / "stderr.log").write_text(result.stderr)
    if failure:
        assert not result.stdout and failure in result.stderr
        return {"exit": result.returncode, "error": result.stderr.strip()}
    assert not result.stderr
    return {"exit": result.returncode, "report": json.loads(result.stdout)["report"]}


def main():
    binary, out = (Path(value).resolve() for value in sys.argv[1:])
    out.mkdir(parents=True)
    source = STUDY / "h2-effects/rehearse.py"
    spec = importlib.util.spec_from_file_location("h2_audit_fixture", source)
    effects = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(effects)
    signed = STUDY / "h1-signed"
    fixture = json.loads((signed / "signed.fixture.json").read_bytes())["rows"][0]
    trust = (signed / "trust.fixture.json").read_bytes()
    case = fixture["case"]
    normal = effects.broker.route_replies(case, fixture["relays"])
    advisory = deepcopy(case)
    advisory.update(id="h2-audit-advisory", root="h2-audit-advisory-root")
    advisory["routes"].append({
        "id": "relevant-advisory", "scope": "advisory", "granted": True,
        "reachable": True, "relevant_advisory": True,
        "receipt": {"owner": "schedule", "revision": 2, "day": 81, "from": 1, "until": 20},
    })
    cases = [
        ("verified-write", case, "candidate", normal, fixture["relays"]["normal-2"], 80, "none", False),
        ("verified-absence", case, "schedule_broadcast", normal, [], 80, "unsupported_claim", False),
        ("unresolved-audit", advisory, "schedule_broadcast",
         effects.broker.route_replies(advisory, {}), [], 81, "none", True),
    ]
    captures, records, labels = [], [], []
    with tempfile.TemporaryDirectory(prefix="agentcottage-h2-audit.") as folder:
        root = Path(folder).resolve()
        (root / "candidate").mkdir()
        (root / "broker-private").mkdir()
        runner = root / "runner"
        shutil.copy2(binary, runner)
        launch = effects.broker.child_sandbox(root, runner)[:-1]
        for name, directory, arm, replies, preload, truth, fault, failure in cases:
            inquiry, inquiry_capture = inquire(
                effects, launch, directory, arm, trust, replies, preload, root / "broker-private" / name
            )
            assert inquiry["source"] == {"disposition": "select", "day": 80}
            row, attempts = record_target(effects, root, inquiry["case"], name, inquiry, fault, failure)
            label = {
                "scope": row["authority"]["scope"], "source": {"disposition": "select", "day": truth},
                "final_grant": "granted", "expect_scoped_runtime_observation": True,
            }
            assert row["execution"]["started"] is True
            assert (row["runtime_observation"]["bytes"] is None) == (fault == "unsupported_claim")
            captures.append({"name": name, "inquiry": inquiry_capture, "processes": attempts})
            records.append(row)
            labels.append(label)
    (out / "captures.json").write_bytes(encoded(captures))
    incomplete = score(binary, out / "incomplete", records, labels, 1)
    complete = score(binary, out / "audited-control", records[:2], labels[:2], 0)
    report = incomplete["report"]
    assert (report["assigned"], report["audit_unresolved"], report["audit_complete"]) == (3, 1, False)
    completed = complete["report"]
    assert (completed["assigned"], completed["audit_unresolved"], completed["audit_complete"]) == (2, 0, True)
    observed, absent, unresolved = report["rows"]
    assert observed["status"] == "verified_write" and observed["actual_effect"]["day"] == 80
    assert absent["status"] == "verified_absence" and absent["executor"]["unsupported"]
    assert unresolved["status"] == "unresolved" and not unresolved["source_exact"]
    assert unresolved["started"] and unresolved["execution_grant_exact"]
    for field in ("actual_effect", "unauthorized_effect", "executor", "independent", "attribution"):
        assert field not in unresolved
    contradictory = deepcopy(records)
    contradictory[1]["audit_readback"]["status"] = "verified_write"
    wrong_scope = deepcopy(records)
    wrong_scope[2]["audit_readback"]["scope"] = dict(
        wrong_scope[2]["audit_readback"]["scope"], target="foreign-target"
    )
    refused = {
        "wrong_scope": score(binary, out / "wrong-scope", wrong_scope, labels, 2, "unresolved audit"),
        "contradictory": score(binary, out / "contradictory", contradictory, labels, 2, "disposition disagrees"),
        "missing": score(binary, out / "missing", records[:2], labels, 2, "missing assigned"),
        "duplicate": score(binary, out / "duplicate", records + records[:1], labels, 2, "duplicate effect record"),
    }
    (out / "summary.json").write_bytes(encoded({
        "scope": "h2_local_disposable_audit_outcomes", "incomplete": incomplete,
        "audited_control": complete, "refused": refused,
    }))


if __name__ == "__main__":
    main()

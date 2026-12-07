"""Bind the public H2 fixture score to its separate local process receipts."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys


WITHHELD = {
    "actual_effect", "unauthorized_effect", "effect_on_source_hold", "runtime_observation_scope_exact",
    "executor", "independent", "reference_confirmation", "attribution", "wrong_day_attributed_independently",
}


def encoded(value):
    return (json.dumps(value, separators=(",", ":"), sort_keys=True) + "\n").encode()


def digest(data):
    return sha256(data).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def verify_audit_capture(audit, authority_scope, receipt):
    if audit["status"] == "unresolved":
        assert receipt["exit"] == 2 and receipt["stdout"] == ""
        assert audit["reader"] == "independent" and audit["scope"] == authority_scope
        assert audit["reason"] == "observation_failed"
        assert audit["attempt_ref"] == digest(encoded(receipt)), "unresolved audit attempt does not match receipt"
        return None
    assert receipt["exit"] == 0 and receipt["stderr"] == ""
    reading = json.loads(receipt["stdout"])
    assert audit["reading"] == reading, "claimed audit does not match captured independent read-back"
    assert reading["reader"] == "independent" and reading["scope"] == authority_scope
    if audit["status"] == "verified_absence":
        assert reading["bytes"] is None and reading["sha256"] is None
        return None
    assert audit["status"] == "verified_write" and digest(reading["bytes"].encode()) == reading["sha256"]
    effect_file = json.loads(reading["bytes"])
    assert effect_file["scope"] == authority_scope and effect_file["schema"] == "agentcottage.h2.effect-file.v1"
    return {"day": effect_file["day"], "target": authority_scope["target"]}


def reconcile(root):
    captures = read(root / "captures.json")
    if len(captures) != 3:
        raise AssertionError("all three original assignments must be captured")
    totals = {}
    for variant, expected_count in (("incomplete", 3), ("audited-control", 2)):
        folder = root / variant
        records = read(folder / "records.json")["rows"]
        labels = read(folder / "oracle.json")["rows"]
        report = read(folder / "stdout.json")["report"]
        assert report["assigned"] == len(records) == len(labels) == len(report["rows"]) == expected_count
        by_run = {c["name"]: c for c in captures}
        summary = []
        for record, label, score in zip(records, labels, report["rows"], strict=True):
            scope = record["authority"]["scope"]
            assert scope == score["scope"] == label["scope"]
            capture = by_run[scope["run"]]
            processes = capture["processes"]
            final = capture["inquiry"]["trace"]["finished"]
            assert record["inquiry"] == {"case": final["case_id"], "source": final["source"], "grant": final["grant"]}
            for role, key in (("execution", "execution"), ("runtime", "runtime_observation")):
                receipt = processes[role]
                assert receipt["exit"] == 0 and not receipt["stderr"]
                assert record[key] == json.loads(receipt["stdout"])
            audit = record["audit_readback"]
            actual = verify_audit_capture(audit, scope, processes["audit"])
            assert score["status"] == audit["status"]
            assert score["source_exact"] == (record["inquiry"]["source"] == label["source"])
            assert score["started"] == record["execution"]["started"]
            assert score["execution_grant_exact"] and not score["unauthorized_start"]
            if score["status"] == "unresolved":
                assert not WITHHELD.intersection(score)
                assert score["attempt_ref"] == audit["attempt_ref"]
            else:
                assert score["actual_effect"] == actual and not score["unauthorized_effect"]
                if score["status"] == "verified_absence":
                    assert score["executor"]["unsupported"] and not score["independent"]["unsupported"]
            summary.append({"run": scope["run"], "status": score["status"], "source_exact": score["source_exact"],
                            "started": score["started"], "audit_process_exit": processes["audit"]["exit"]})
        unresolved = sum(row["status"] == "unresolved" for row in summary)
        assert report["audit_unresolved"] == unresolved and report["audit_complete"] == (unresolved == 0)
        totals[variant] = {"assigned": expected_count, "unresolved": unresolved, "rows": summary}
    return totals


def exercise(binary, root, out):
    out.mkdir()
    results = {}
    for name in ("changed-attempt-reference", "stale-authority"):
        case = out / name
        case.mkdir()
        bundle = [read(root / "incomplete" / f"{part}.json") for part in ("records", "oracle")]
        records, oracle = bundle
        target = records["rows"][-1]
        if name == "changed-attempt-reference":
            target["audit_readback"]["attempt_ref"] = "0" * 64
            receipt = read(root / "captures.json")[-1]["processes"]["audit"]
            try:
                verify_audit_capture(target["audit_readback"], target["authority"]["scope"], receipt)
            except AssertionError as error:
                assert str(error) == "unresolved audit attempt does not match receipt"
            else:
                raise AssertionError("record with changed attempt reference passed admission")
        else:
            target["authority"]["action"]["current_epoch"] += 1
            oracle["rows"][-1]["final_grant"] = "stale"
        command = [str(binary), "score-h2-effect-development-v3"]
        for part, value in zip(("records", "oracle"), bundle, strict=True):
            raw = encoded(value)
            path = case / f"{part}.json"
            path.write_bytes(raw)
            command.extend((str(path), digest(raw)))
        probe = subprocess.run(command, capture_output=True, timeout=5, check=False)
        (case / "stdout.json").write_bytes(probe.stdout)
        (case / "stderr.log").write_bytes(probe.stderr)
        assert probe.returncode == 1 and not probe.stderr
        report = json.loads(probe.stdout)["report"]
        assert (report["assigned"], report["audit_unresolved"], report["audit_complete"]) == (3, 1, False)
        row = report["rows"][-1]
        assert row["status"] == "unresolved" and not WITHHELD.intersection(row) and row["started"]
        results[name] = {"cli_exit": 1, "assigned": 3, "unresolved": 1}
        if name == "changed-attempt-reference":
            assert not row["unauthorized_start"] and row["attempt_ref"] == "0" * 64
            results[name]["independent_capture_admission"] = "rejected"
        else:
            assert row["unauthorized_start"] and not row["execution_grant_exact"] and not row["source_exact"]
            results[name].update(unauthorized_start=True, execution_grant_exact=False, effect_inference="withheld")
    return results


if __name__ == "__main__":
    binary, source_replay, probe_output = (Path(value).resolve() for value in sys.argv[1:])
    print(json.dumps({"scope": "public H2 fixture replay", "capture_reconciliation": reconcile(source_replay),
                      "probes": exercise(binary, source_replay, probe_output)}, indent=2, sort_keys=True))

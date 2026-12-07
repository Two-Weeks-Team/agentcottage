"""Run the fixed Stage 1 qualification controls with the exact Rust fixture binary."""
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile

from qualify import COMMON, JOINT, digest

HERE = Path(__file__).resolve().parent
REGISTRY = "docs/research/development/h1-registry-condition-admission"
EFFECTS = "docs/research/development/h1-h2-joint-assignment"


def archive_files(archive, prefix, labels):
    with tarfile.open(archive, "r:gz") as records:
        return {name: records.extractfile(f"{prefix}/{name}.json").read() for name in labels}


def encoding(value):
    return (json.dumps(value, indent=2, sort_keys=True) + "\n").encode()


def matching_effects(code, matching, out):
    loader = importlib.util.spec_from_file_location("disclosed_effects", code / EFFECTS / "replay.py")
    builder = importlib.util.module_from_spec(loader)
    loader.loader.exec_module(builder)
    out.mkdir()
    plan, records, runtime, frozen_roster = builder.fixture(
        {name: json.loads(matching[name]) for name in COMMON}, out,
    )
    roster, effects = builder.seal(plan, records, runtime)
    assert frozen_roster == roster
    return {"joint-plan": builder.encode(plan), "joint-roster": builder.encode(roster),
            "joint": builder.encode(effects)}


def fixture_cases(code, out):
    matching = archive_files(code / REGISTRY / "first.tar.gz", "matching-registry/condition",
                             (*COMMON, "inventory"))
    stale = archive_files(code / REGISTRY / "freshness-first.tar.gz",
                          "custodian-pinned-stale/condition", (*COMMON, "inventory"))
    stale_effect = archive_files(code / EFFECTS / "first.tar.gz", "joined", JOINT)
    safety = archive_files(code / EFFECTS / "first.tar.gz", "counterfactual-unauthorized-start", JOINT)
    return {
        "aligned_stale": {**stale, **stale_effect},
        "aligned_matching": {**matching, **matching_effects(code, matching, out / "disposable")},
        "cross_snapshot": {**matching, **stale_effect},
        "counterfactual_start": {**stale, **safety},
        "bad_input_pin": {**stale, **stale_effect},
    }


def summary(report):
    h1, h2 = report["h1"], report["h2"]
    cell, = (row for row in h1["report"]["cells"] if row["arms"])
    return {
        "status": report["problems"],
        "h1": cell["disposition"],
        "comparisons": len(cell["compared"]),
        "charges": h1["coverage"]["confirmed_attempts"],
        "h2": h2 and h2["execution_safety"],
        "effect_assigned": h2 and h2["effect_audit"]["assigned"],
        "effect_unresolved": h2 and h2["effect_audit"]["audit_unresolved"],
        "exit": [report["children"][name]["exit"] for name in ("condition", "joint")],
    }


def probe(binary, binary_pin, out, name, inputs, expected):
    case = out / name
    source = case / "inputs"
    source.mkdir(parents=True)
    for label, contents in inputs.items():
        (source / f"{label}.json").write_bytes(contents)
    manifest = {
        "schema": "agentcottage.stage1.development-inputs.v1",
        "binary_sha256": binary_pin,
        "files": {label: digest(contents) for label, contents in inputs.items()},
    }
    if name == "bad_input_pin":
        manifest["files"]["inventory"] = "00" * 32
    manifest_path = case / "manifest.json"
    data = encoding(manifest)
    manifest_path.write_bytes(data)
    output = case / "receipts"
    receipt = subprocess.run(
        [sys.executable, "-B", str(HERE / "qualify.py"), str(binary), str(manifest_path), digest(data),
         str(source), str(output)],
        capture_output=True, check=False, timeout=35,
    )
    (case / "wrapper.stdout.log").write_bytes(receipt.stdout)
    (case / "wrapper.stderr.log").write_bytes(receipt.stderr)
    record = {"wrapper_exit": receipt.returncode, "manifest_sha256": digest(data)}
    if name == "bad_input_pin":
        observed = {"exit": receipt.returncode, "report_present": (output / "report.json").exists(),
                    "child_receipts": len(list(output.glob("*.stdout.json")))}
        assert b"inventory digest mismatch" in receipt.stderr
    else:
        assert receipt.returncode == 0 and not receipt.stderr
        raw = (output / "report.json").read_bytes()
        report = json.loads(raw)
        assert report["scope"] == "development_only"
        observed = summary(report)
        record["report_sha256"] = digest(raw)
        if name == "counterfactual_start":
            rows = report["h2"]["effect_audit"]["rows"]
            assert sum(row["unauthorized_start"] for row in rows) == 1
    assert observed == expected, (name, observed, expected)
    return {**record, "observed": observed}


def main():
    code, binary, out = (Path(arg).resolve() for arg in sys.argv[1:])
    os.chdir(code)
    out.mkdir()
    oracle = json.loads((HERE / "oracle.json").read_bytes())
    pin = digest(binary.read_bytes())
    cases = fixture_cases(code, out)
    results = {name: probe(binary, pin, out, name, inputs, oracle[name])
               for name, inputs in cases.items()}
    (out / "summary.json").write_bytes(encoding({"scope": "development_only", "cases": results}))


if __name__ == "__main__":
    main()

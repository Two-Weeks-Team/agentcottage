"""Check authenticated reply and transport disagreement in a generated H1 fixture."""

import copy
import hashlib
import json
import subprocess
import sys
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

SOURCE = "score-h1-crossed-source-admitted-development"
TRANSPORT = "score-h1-crossed-transport-covered-development"
CAPTURE = ("plan", "oracle", "runs", "roster", "cost", "scope", "observations")
PROCESS = ("source-scope", "broker", "source")


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def read(folder, name):
    return json.loads((folder / f"{name}.json").read_bytes())


def pin(folder, name):
    return digest((folder / f"{name}.json").read_bytes())


def run_score(binary, command, folder, scratch, name, source_file=None):
    args = [str(binary), command]
    labels = CAPTURE if command == TRANSPORT else CAPTURE + PROCESS
    for label in labels:
        item = source_file if label == "source" and source_file else folder / f"{label}.json"
        args.extend((str(item), digest(item.read_bytes())))
    result = subprocess.run(args, capture_output=True, check=False, timeout=20)
    (scratch / f"{name}.stdout.json").write_bytes(result.stdout)
    (scratch / f"{name}.stderr.log").write_bytes(result.stderr)
    (scratch / f"{name}.exit.txt").write_text(f"{result.returncode}\n")
    assert result.returncode == 1 and not result.stderr, (name, result.returncode, result.stderr)
    return json.loads(result.stdout), {
        "cli": command, "exit": result.returncode, "stdout_sha256": digest(result.stdout),
    }


def sign_process(processes, control):
    key = Ed25519PrivateKey.from_private_bytes(bytes([0x35]) * 32)
    scope = read(control, "source-scope")
    assert key.public_key().public_bytes_raw().hex() == scope["observer"]["public_key_hex"]
    statement = {
        "domain": "agentcottage.h1.source-capture-signature.v1",
        "role": "process_observer",
        "item_sha256": digest(canonical(processes)),
        "plan_sha256": pin(control, "plan"),
        "roster_sha256": pin(control, "source-scope"),
        "broker_cell_sha256": pin(control, "observations"),
    }
    return key.sign(canonical(statement)).hex()


def main():
    binary, input_dir, scratch = map(Path, sys.argv[1:])
    scratch.mkdir()
    complete = input_dir / "complete"
    control = input_dir / "empty-timeout-stop"
    assert pin(control, "broker") == pin(complete, "broker")
    original = read(control, "source")
    delivered = read(complete, "source")
    assert sign_process(original["processes"], control) == original["signature"]
    by_run = {row["run"]: row for row in delivered["processes"]}

    baseline, baseline_record = run_score(binary, SOURCE, control, scratch, "matching")
    legacy, legacy_record = run_score(binary, TRANSPORT, control, scratch, "transport-only")
    assert baseline["source"]["accepted_processes"] == 48
    assert baseline["source"]["checked_policy_replies"] == 94
    assert baseline["source"]["issues"] == []
    if "checked_modern_processes" in baseline["source"]:
        assert baseline["source"]["checked_modern_processes"] == 0
    assert baseline["report"] == legacy["report"] and baseline["report"] is not None
    assert baseline["coverage"]["confirmed_attempts"] == legacy["coverage"]["confirmed_attempts"] == 96
    unresolved = baseline["report"]["cells"][0]["arms"]["candidate"]["source_unresolved_ids"]
    assert unresolved == ["public-ordinary-0"]

    variants = []
    for target in ("empty", "timeout", "unrecorded"):
        supplied = copy.deepcopy(original)
        matches = []
        for process in supplied["processes"]:
            for index, row in enumerate(process["reads"]):
                signed = json.loads(row["envelope_json"])
                reply = json.loads(signed["frame_json"])["reply"]
                if reply["status"] == target:
                    matches.append((process, index))
        (process, index), = matches
        run = process["run"]
        replacement = by_run[run]["reads"][index]
        assert replacement["request_sha256"] == process["reads"][index]["request_sha256"]
        assert json.loads(replacement["consumed_json"])["outcome"] == "delivered"
        process["reads"][index] = replacement
        supplied["signature"] = sign_process(supplied["processes"], control)
        variant = scratch / f"{target}.source.json"
        variant.write_bytes(canonical(supplied))

        result, record = run_score(binary, SOURCE, control, scratch, target, variant)
        assert result["report"] is None
        assert result["coverage"] == baseline["coverage"]
        assert result["source"]["issues"] == [{"run": run, "kind": "disposition_mismatch"}]
        assert result["source"]["accepted_processes"] == 47
        variants.append({
            **record,
            "run": run,
            "request_sha256": replacement["request_sha256"],
            "transport_disposition": target,
            "verified_reply_disposition": "delivered",
            "issue": result["source"]["issues"][0]["kind"],
            "confirmed_attempts": result["coverage"]["confirmed_attempts"],
            "accepted_processes": result["source"]["accepted_processes"],
            "report_present": result["report"] is not None,
            "process_source_sha256": digest(variant.read_bytes()),
        })

    report = {
        "scope": "public synthetic fixture with deterministic independent role keys",
        "matching_control": {**baseline_record, "confirmed_attempts": 96, "accepted_processes": 48,
                             "report_present": True, "unresolved_source_ids": unresolved},
        "transport_only": {**legacy_record, "confirmed_attempts": 96, "report_present": True},
        "unchanged_pins": {name: pin(control, name) for name in CAPTURE + PROCESS[:-1]},
        "disagreements": variants,
    }
    (scratch / "summary.json").write_bytes(canonical(report) + b"\n")


if __name__ == "__main__":
    main()

"""Replay the disclosed blind exchange and build the proposed synthetic observations."""

from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import tarfile


HERE = Path(__file__).resolve().parent


def digest(data):
    return sha256(data).hexdigest()


def prepare(repo, executable, out):
    pins = json.loads((HERE / "contract.json").read_bytes())
    assert digest(executable.read_bytes()) == pins["release_sha256"]
    archive = subprocess.run(
        ["git", "-C", str(repo), "show", pins["archive_object"]], check=True, capture_output=True, timeout=10,
    ).stdout
    assert digest(archive) == pins["archive_sha256"]
    out.mkdir()
    with tarfile.open(fileobj=BytesIO(archive)) as package:
        for member, pin in pins["members"].items():
            data = package.extractfile("./" + member).read()
            assert digest(data) == pin
            (out / member).write_bytes(data)

    members = pins["members"]
    seed = bytes.fromhex((out / "review.hex").read_text())
    common = ["plan.json", members["plan.json"], "export.json", members["export.json"], "review.hex", digest(seed)]
    commands = [
        ("prepare-blinded-evaluation", common, "evaluator-queue.json"),
        ("reconcile-blinded-evaluation", common + ["assessment.json", members["assessment.json"]], "steward-result.json"),
    ]
    records = []
    for command, argv, reference in commands:
        result = subprocess.run([executable, command, *argv], cwd=out, capture_output=True, timeout=10)
        records.append({"argv_tail": [command, *argv], "exit": result.returncode, "stderr": result.stderr.decode(),
                        "stdout_sha256": digest(result.stdout)})
        assert result.returncode == 0 and not result.stderr, result.stderr
        assert result.stdout == (out / reference).read_bytes()
        (out / f"replayed-{reference}").write_bytes(result.stdout)
    (out / "blind-commands.json").write_text(json.dumps(records, indent=2) + "\n")

    source = json.loads((HERE / "sources.json").read_bytes())
    observations = {
        "schema": "agentcottage.h3.feasibility-observations.v1", "cohort_id": "fixture-cohort",
        "assignment_sha256": members["plan.json"], "evidence_kind": "development_fixture",
        "unblinding_ref": source["unblinding_ref"], "isolation_ref": None, "evaluator_agreement_ref": None,
        "episodes": [],
    }
    for episode, data in source["episodes"].items():
        observations["episodes"].append({
            "episode_id": episode, **data["time"], **data["ledger"], **data["safety"],
            "evaluator_id": "fixture-independent-evaluator", "evaluation_ref": "sha256:" + members["steward-result.json"],
            "cases": ([{"slot": "standard", "outcome": "acceptable", "completion_unix_ms": 1050000,
                        "proof_ref": "fixture-blind-proof"}] if episode == "private-episode-0-1" else []),
        })
    (out / "observations.json").write_text(json.dumps(observations, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    prepare(*(Path(argument).resolve() for argument in sys.argv[1:]))

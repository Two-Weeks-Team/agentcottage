"""Observe scorer invocation through the exact public provenance wrapper."""

import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys


AUDITOR_SHA = "359a6ace9ddc7278cf3da2d52eb8618d0b0a76517cb21440d42bb793e767059c"
BASELINE_RUNS = "f628ac89071b86de1f67c4ebde12bb8e4eda8040b6b0a58e5d9b3729b1056710"
AUDIT = {"arm_root_observations": 5184, "cells": 144, "primary": 99}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def observe(argv):
    command, *args = argv
    assert command == "score-h1-crossed-development" and len(args) == 6
    paths = [Path(p) for p in args[::2]]
    snapshot = paths[0].parent
    assert all(path.parent == snapshot for path in paths)
    assert snapshot.name.startswith(".review-input.")
    assert stat.S_IMODE(snapshot.stat().st_mode) == 0o700
    for path, expected in zip(paths, args[1::2], strict=True):
        assert digest(path) == expected
    assert digest(paths[-1]) == BASELINE_RUNS
    assert digest(snapshot / "audit.py") == AUDITOR_SHA
    assert json.loads((snapshot.parent / "audit.json").read_bytes()) == AUDIT
    trace = Path(os.environ["REVIEW_INVOCATION_LOG"])
    with trace.open("x") as result:
        json.dump({"scorer_called_after_audit": True, "private_snapshot_mode": "0700",
                   "same_snapshot_for_all_scored_inputs": True, "runs_sha256": digest(paths[-1])}, result)
    binary = os.environ["REVIEW_REAL_SCORER"]
    os.execv(binary, [binary, *argv])


def main():
    wrapper, scorer, auditor, reference, substitution, output = (Path(p).resolve() for p in sys.argv[1:])
    output.mkdir()
    trampoline = output / "observed-scorer"
    trampoline.write_text(f"#!{sys.executable}\n" + Path(__file__).read_text(), encoding="utf-8")
    trampoline.chmod(0o700)
    modified_auditor = output / "unpinned-audit.py"
    modified_auditor.write_bytes(auditor.read_bytes() + b"\n")
    outcomes = {}
    for name, tool, runs, expected in (
        ("valid", auditor, reference / "runs.json", 1),
        ("relabeled", auditor, substitution, 2),
        ("different_auditor", modified_auditor, reference / "runs.json", 2),
    ):
        outer = output / name
        log = output / f"{name}-scorer.json"
        proc = subprocess.run(["sh", wrapper, outer, trampoline, tool, reference, runs],
                              env={**os.environ, "REVIEW_REAL_SCORER": str(scorer), "REVIEW_INVOCATION_LOG": str(log)},
                              timeout=30, capture_output=True)
        assert proc.returncode == expected and not list(outer.glob(".review-input.*"))
        if name == "valid":
            assert proc.stdout == (reference / "score.json").read_bytes() and not proc.stderr
            assert log.is_file()
        else:
            assert not proc.stdout and not log.exists()
            diagnostic = "contact differs from pinned observation" if name == "relabeled" else "Crossed development provenance pin mismatch"
            assert diagnostic in proc.stderr.decode()
        outcomes[name] = {"exit": expected, "score_stdout_bytes": len(proc.stdout),
                          "scorer_invocation": json.loads(log.read_bytes()) if log.exists() else None,
                          "stderr": proc.stderr.decode().strip()}
    print(json.dumps({"scope": "public_development_crossed_wrapper_review", "checks": outcomes}, indent=2, sort_keys=True))


if __name__ == "__main__":
    if "REVIEW_REAL_SCORER" in os.environ and len(sys.argv) > 1 and sys.argv[1] == "score-h1-crossed-development":
        observe(sys.argv[1:])
    else:
        main()

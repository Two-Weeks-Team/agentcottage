"""Check stored public simulation masks and re-inverted binomial tails."""

from collections import Counter
import hashlib
from itertools import product
import json
import math
from pathlib import Path
import subprocess
import sys

from scipy.stats import binom


def pin(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def main():
    binary, replay = (Path(path).resolve() for path in sys.argv[1:])
    design = replay / "design.fixture.json"
    checks = {}

    def invoke(name, expected_exit=0, *, run_pin=None):
        source = replay / f"{name}.fixture.json"
        proc = subprocess.run([binary, "audit-simulation-power", design, pin(design), source,
                               run_pin or pin(source)], capture_output=True, timeout=15)
        assert proc.returncode == expected_exit
        if expected_exit:
            assert not proc.stdout and proc.stderr
        else:
            assert not proc.stderr and proc.stdout == (replay / f"{name}-audit.json").read_bytes()
        checks[name if run_pin is None else "wrong_run_sha"] = {
            "exit": proc.returncode, "stdout_empty": not proc.stdout, "stderr": proc.stderr.decode().strip()
        }
        return json.loads(proc.stdout) if proc.stdout else None

    full = invoke("full")
    incomplete = invoke("incomplete")
    refusals = {"extra-size": "H3 simulation run is outside the prespecified grid",
                "duplicate": "H3 simulation grid contains a duplicate cell",
                "missing-mask-bin": "invalid H3 six-bit histogram",
                "changed-design": "H3 simulation schema or frozen design binding mismatch"}
    for label, error in refusals.items():
        invoke(label, 2)
        assert checks[label]["stderr"] == error
    invoke("full", 2, run_pin="0" * 64)

    design_scenarios = {row["id"] for row in read(design)["scenarios"]}
    planned = set(product(range(12, 61), design_scenarios))
    assert len(planned) == 98
    maximum_tail_error = 0.0
    tail_checks = Counter()
    incomplete_dispositions = {}
    for name, report in (("full", full), ("incomplete", incomplete)):
        assert report["scope"] == "private_monte_carlo_design_audit_only"
        captured = read(replay / f"{name}.fixture.json")
        assert captured["design_sha256"] == pin(design)
        masks = {(cell["matched_blocks"], cell["scenario"]): cell["histogram"] for cell in captured["cells"]}
        plotted = {(i["matched_blocks"], row["scenario"]): row
                   for i in report["audit"]["blocks"] for row in i["scenarios"]}
        assert set(plotted) == planned and len(report["audit"]["blocks"]) == 49
        assert set(masks) <= planned and len(masks) == (98 if name == "full" else 97)
        for key, reported in plotted.items():
            histogram = masks.get(key)
            if histogram is None:
                assert reported["disposition"] == "missing" and reported["trials"] is None
                assert reported["estimates"] is None
                incomplete_dispositions[reported["disposition"]] = {"blocks": key[0], "scenario": key[1], "trials": None}
                continue
            total = sum(histogram)
            assert total == reported["trials"]
            if total < 10000:
                assert reported["disposition"] == "under_replicated" and total == 9999
                incomplete_dispositions[reported["disposition"]] = {"blocks": key[0], "scenario": key[1], "trials": total}
            outcomes = reported["estimates"]
            marginal = [sum(count for mask, count in enumerate(histogram) if (mask >> bit) & 1) for bit in range(6)]
            for count, rate in zip([*marginal, histogram[63]], [*outcomes["components"], outcomes["all_six"]], strict=True):
                assert rate["events"] == count and rate["point"] == count / total
                lo, hi = rate["lower_95"], rate["upper_95"]
                if count:
                    error = abs(float(binom.sf(count - 1, total, lo)) - 0.05)
                    maximum_tail_error = max(maximum_tail_error, error)
                    tail_checks[name] += 1
                else:
                    assert lo == 0
                if count < total:
                    error = abs(float(binom.cdf(count, total, hi)) - 0.05)
                    maximum_tail_error = max(maximum_tail_error, error)
                    tail_checks[name] += 1
                else:
                    assert hi == 1
    assert maximum_tail_error < 1e-10 and tail_checks == {"full": 1372, "incomplete": 1358}
    assert full["audit"]["grid_complete"] and not incomplete["audit"]["grid_complete"]
    assert incomplete["audit"]["first_size_meeting_numerical_screen"] is None

    alternatives = {block["matched_blocks"]: row for block in full["audit"]["blocks"]
                    for row in block["scenarios"] if row["purpose"] == "joint_power_alternative"}
    assert alternatives[12]["estimates"]["components"] == alternatives[16]["estimates"]["components"]
    for size, events, classification in ((12, 4600, "contradicted"), (13, 9000, "inconclusive"), (16, 9100, "supported")):
        assert alternatives[size]["estimates"]["all_six"]["events"] == events
        assert alternatives[size]["disposition"] == classification
    assert alternatives[13]["estimates"]["all_six"]["lower_95"] < 0.90
    assert all(math.isclose(rate["point"], 0.91) for rate in alternatives[12]["estimates"]["components"])
    print(json.dumps({"scope": "development_monte_carlo_aggregate_review_only", "planned_cells": len(planned),
                      "tail_checks": dict(tail_checks), "maximum_tail_residual": format(maximum_tail_error, ".5g"),
                      "replayed_joint_examples": {size: alternatives[size]["estimates"]["all_six"] for size in (12, 13, 16)},
                      "incomplete_dispositions": incomplete_dispositions, "incomplete_withheld_screen_size": True,
                      "cli": checks}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

"""Confirm a prespecified 12,000-replicate artificial H3 grid."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

from scipy.stats import binom


def encoded(value):
    return (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()


def write(path, value):
    payload = encoded(value)
    path.write_bytes(payload)
    return sha256(payload).hexdigest()


def check(binary, contract, out):
    out.mkdir()
    count = contract["replicates_per_cell"]
    first, last = contract["searched_sizes"]
    sizes = list(range(first, last + 1))
    boundaries = contract["boundary_successes_each_component"]
    joint = [contract["joint_successes"].get(str(size), contract["joint_successes"]["other"]) for size in sizes]
    null_tail = float(binom.cdf(boundaries, count, 0.05))
    alternative_tails = [float(binom.sf(successes - 1, count, 0.90)) for successes in joint]
    oracle = contract["oracle"]
    assert null_tail == oracle["boundary_tail"]
    assert alternative_tails[:2] == [oracle["size_12_alternative_tail"], oracle["size_13_alternative_tail"]]
    thresholds = (0.05, 0.05 / len(sizes))
    choices = [min(size for size, tail in zip(sizes, alternative_tails, strict=True) if max(null_tail, tail) <= alpha)
               for alpha in thresholds]
    assert choices == [oracle["expected_nominal_first_size"], oracle["expected_adjusted_first_size"]]

    design = out / "design.json"
    design_pin = write(design, {"schema": "agentcottage.h3.simulation-audit-design.v1",
                                "fixed_replicates_per_cell": count, "scenarios": [
        {"id": "boundary", "purpose": "boundary_null", "true_null_mask": 63, "model_ref": "public assigned counts"},
        {"id": "alternative", "purpose": "joint_power_alternative", "true_null_mask": 0, "model_ref": "public assigned counts"},
    ]})
    cells = []
    for size, successes in zip(sizes, joint, strict=True):
        for name, k in (("boundary", boundaries), ("alternative", successes)):
            cells.append({"matched_blocks": size, "scenario": name, "histogram": [count - k] + [0] * 62 + [k]})
    runs = out / "runs.json"
    runs_pin = write(runs, {"schema": "agentcottage.h3.simulation-mask-histograms.v1",
                            "design_sha256": design_pin, "cells": cells})
    result = subprocess.run([binary, "audit-size-selection", design, design_pin, runs, runs_pin],
                            capture_output=True, timeout=12, check=False)
    (out / "stdout.json").write_bytes(result.stdout)
    (out / "stderr.log").write_bytes(result.stderr)
    assert result.returncode == 0 and result.stderr == b""
    report = json.loads(result.stdout)
    assert report["schema"] == "agentcottage.h3.simulation-size-selection.v2"
    audit = report["audit"]
    assert audit["grid_complete"] is oracle["expected_complete"]
    assert audit["fixed_replicates_per_cell"] == count and audit["searched_sizes"] == len(sizes)
    assert [audit["nominal_first_size"], audit["adjusted_first_size"]] == choices
    assert [row["eligible"] for row in audit["blocks"]] == [max(null_tail, tail) <= thresholds[1] for tail in alternative_tails]
    return {"scope": contract["scope"], "declared_replicates": count, "cells": len(cells), "grid_complete": True,
            "nominal_selected": choices[0], "adjusted_selected": choices[1], "exit": result.returncode,
            "design_sha256": design_pin, "runs_sha256": runs_pin, "output_sha256": sha256(result.stdout).hexdigest()}


if __name__ == "__main__":
    binary, input_plan, output = map(Path, sys.argv[1:])
    print(json.dumps(check(binary.resolve(), json.loads(input_plan.read_bytes()), output), indent=2, sort_keys=True))

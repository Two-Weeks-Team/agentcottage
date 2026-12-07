"""Run prespecified synthetic size searches and reconcile the exact bounds."""

import copy
import hashlib
import json
import subprocess
import sys
from pathlib import Path

import scipy
from scipy.stats import beta


def write(path, value):
    data = (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()
    path.write_bytes(data)
    return hashlib.sha256(data).hexdigest()


def histogram(successes):
    counts = [0] * 64
    counts[0] = 10_000 - successes
    counts[63] = successes
    return counts


def main():
    binary, output = map(Path, sys.argv[1:])
    binary = binary.resolve()
    output.mkdir(parents=True, exist_ok=True)
    design = output / "design.json"
    design_pin = write(design, {
        "schema": "agentcottage.h3.simulation-audit-design.v1",
        "scenarios": [
            {"id": "boundary-six", "purpose": "boundary_null", "true_null_mask": 63,
             "model_ref": "developer-assigned-boundary-counts"},
            {"id": "joint-alternative", "purpose": "joint_power_alternative", "true_null_mask": 0,
             "model_ref": "developer-assigned-joint-counts"},
        ],
    })
    joint_counts = {12: 9070, 13: 9100}
    runs = {"schema": "agentcottage.h3.simulation-mask-histograms.v1",
            "design_sha256": design_pin, "cells": [
                {"matched_blocks": size, "scenario": scenario, "histogram": histogram(count)}
                for size in range(12, 61)
                for scenario, count in [("boundary-six", 350),
                                        ("joint-alternative", joint_counts.get(size, 9500))]
            ]}

    def execute(name, data, pin_override=None):
        path = output / (name + "-runs.json")
        digest = write(path, data)
        return subprocess.run([str(binary), "audit-size-selection", str(design), design_pin,
                               str(path), pin_override or digest], capture_output=True,
                              text=True, timeout=10, check=False)

    def accepted(name, data):
        result = execute(name, data)
        assert result.returncode == 0 and not result.stderr, (result.returncode, result.stderr)
        (output / (name + "-report.json")).write_text(result.stdout)
        report = json.loads(result.stdout)
        assert report["scope"] == "private_monte_carlo_size_selection_only"
        return report["audit"]

    power = accepted("power-boundary", runs)
    assert power["grid_complete"] and power["searched_sizes"] == 49
    assert power["nominal_first_size"] == 12 and power["adjusted_first_size"] == 13
    tail = 0.05 / 49
    assert power["per_size_tail"] == tail
    differences = []
    for size, block in enumerate(power["blocks"], 12):
        assert block["matched_blocks"] == size and block["incomplete_scenarios"] == []
        assert block["eligible"] == (size != 12)
        events = joint_counts.get(size, 9500)
        differences.extend([
            abs(block["maximum_null_upper"] - float(beta.ppf(1 - tail, 351, 9650))),
            abs(block["minimum_joint_power_lower"] - float(beta.ppf(tail, events, 10001 - events))),
        ])
    assert len(differences) == 98 and max(differences) < 5e-10

    changed_null = copy.deepcopy(runs)
    changed_null["cells"][0]["histogram"] = histogram(440)
    changed_null["cells"][1]["histogram"] = histogram(9500)
    null = accepted("null-boundary", changed_null)
    first = null["blocks"][0]
    assert null["nominal_first_size"] == 12 and null["adjusted_first_size"] == 13
    assert first["maximum_null_upper"] > 0.05 and first["minimum_joint_power_lower"] >= 0.90
    assert first["eligible"] is False

    incomplete = copy.deepcopy(runs)
    incomplete["cells"].pop()
    incomplete["cells"][-1]["histogram"][0] -= 1
    withheld = accepted("incomplete", incomplete)
    last = withheld["blocks"][-1]
    assert len(withheld["blocks"]) == 49 and not withheld["grid_complete"]
    assert withheld["nominal_first_size"] is None and withheld["adjusted_first_size"] is None
    assert last["eligible"] is None and last["maximum_null_upper"] is None
    assert last["minimum_joint_power_lower"] is None
    assert last["incomplete_scenarios"] == [{"scenario": "boundary-six", "trials": 9999},
                                            {"scenario": "joint-alternative", "trials": None}]

    duplicate = {**runs, "cells": [*runs["cells"], runs["cells"][0]]}
    refusals = {}
    for name, fixture, pin, expected in [
        ("duplicate-cell", duplicate, None, "H3 simulation grid contains a duplicate cell"),
        ("wrong-pin", runs, "0" * 64, "input bytes differ from the supplied freeze digest"),
    ]:
        result = execute(name, fixture, pin)
        assert result.returncode == 2 and not result.stdout and result.stderr.strip() == expected
        refusals[name] = {"exit": result.returncode, "stderr": expected, "stdout_bytes": 0}

    summary = {"scope": "public_development_histograms", "scipy": scipy.__version__,
               "exact_bounds_compared": len(differences),
               "maximum_absolute_difference": format(max(differences), ".12g"),
               "nominal_first_size": 12, "adjusted_first_size": 13,
               "power_boundary": power["blocks"][:2], "null_boundary": first,
               "withheld_size": last, "refusals": refusals}
    write(output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


if __name__ == "__main__":
    main()

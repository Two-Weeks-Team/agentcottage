"""Exercise the public Monte Carlo audit and compare its limits to SciPy."""

import copy
import hashlib
import json
import subprocess
import sys
from pathlib import Path

import scipy
from scipy.stats import beta


def write(path, contents):
    data = (json.dumps(contents, sort_keys=True, separators=(",", ":")) + "\n").encode()
    path.write_bytes(data)
    return hashlib.sha256(data).hexdigest()


def hist(complete, failed_mask=0):
    values = [0] * 64
    values[63] = complete
    values[failed_mask] = 10_000 - complete
    return values


def generate(pin):
    cells = []
    for blocks in range(12, 61):
        power = hist(9_100 if blocks != 13 else 9_000)
        if blocks == 12:
            power = [0] * 64
            for component in range(6):
                power[63 ^ (1 << component)] = 900
            power[63] = 4_600
        boundary = hist({14: 600, 15: 500}.get(blocks, 400))
        for name, counts in [("boundary-six", boundary), ("paired-alternative", power)]:
            cells.append({"matched_blocks": blocks, "scenario": name, "histogram": counts})
    return {"schema": "agentcottage.h3.simulation-mask-histograms.v1", "design_sha256": pin, "cells": cells}


def scipy_reconcile(report):
    comparisons = 0
    max_difference = 0.0
    for block in report["audit"]["blocks"]:
        for scenario in block["scenarios"]:
            if scenario["estimates"] is None:
                continue
            trials = scenario["trials"]
            for rate in [*scenario["estimates"]["components"], scenario["estimates"]["all_six"]]:
                events = rate["events"]
                low = float(beta.ppf(0.05, events, trials - events + 1)) if events else 0.0
                high = float(beta.ppf(0.95, events + 1, trials - events)) if events < trials else 1.0
                max_difference = max(max_difference, abs(low - rate["lower_95"]), abs(high - rate["upper_95"]))
                comparisons += 2
    assert comparisons == 1372 and max_difference < 5e-10
    return {"scipy": scipy.__version__, "limit_comparisons": comparisons,
            "maximum_absolute_difference": format(max_difference, ".12g")}


def main():
    binary, out = map(Path, sys.argv[1:])
    binary = binary.resolve()
    out.mkdir(parents=True, exist_ok=True)
    design = out / "design.fixture.json"
    design_pin = write(design, {
        "schema": "agentcottage.h3.simulation-audit-design.v1",
        "scenarios": [
            {"id": "boundary-six", "purpose": "boundary_null", "true_null_mask": 63,
             "model_ref": "public-hypothetical-boundary-histogram"},
            {"id": "paired-alternative", "purpose": "joint_power_alternative", "true_null_mask": 0,
             "model_ref": "public-hypothetical-0.65-time-0.85-cost-zero-quality-loss"},
        ],
    })
    runs = generate(design_pin)

    def execute(name, data):
        path = out / (name + ".fixture.json")
        pin = write(path, data)
        return subprocess.run([str(binary), "audit-simulation-power", str(design), design_pin,
                               str(path), pin], capture_output=True, text=True, timeout=10, check=False)

    def accepted(name, data):
        outcome = execute(name, data)
        assert outcome.returncode == 0 and not outcome.stderr, outcome.stderr
        (out / (name + "-audit.json")).write_text(outcome.stdout)
        return json.loads(outcome.stdout)

    observed = accepted("full", runs)
    study = observed["audit"]
    assert observed["scope"] == "private_monte_carlo_design_audit_only"
    assert study["grid_complete"] and len(study["blocks"]) == 49
    assert study["first_size_meeting_numerical_screen"] == 16
    by_size = {row["matched_blocks"]: row["scenarios"] for row in study["blocks"]}
    assert by_size[12][1]["disposition"] == "contradicted"
    assert by_size[13][1]["disposition"] == "inconclusive"
    assert by_size[14][0]["disposition"] == "contradicted"
    assert by_size[15][0]["disposition"] == "inconclusive"
    assert by_size[16][0]["disposition"] == by_size[16][1]["disposition"] == "supported"
    disjoint = by_size[12][1]["estimates"]
    correlated = by_size[16][1]["estimates"]
    assert disjoint["components"] == correlated["components"]
    assert disjoint["all_six"]["events"] == 4600 and correlated["all_six"]["events"] == 9100
    numerical_check = scipy_reconcile(observed)

    incomplete = copy.deepcopy(runs)
    incomplete["cells"].pop()
    incomplete["cells"][-1]["histogram"][0] -= 1
    withheld = accepted("incomplete", incomplete)["audit"]
    assert len(withheld["blocks"]) == 49 and not withheld["grid_complete"]
    assert withheld["first_size_meeting_numerical_screen"] is None
    last = withheld["blocks"][-1]["scenarios"]
    assert last[0]["disposition"] == "under_replicated" and last[0]["trials"] == 9999
    assert last[1]["disposition"] == "missing" and last[1]["trials"] is None

    failures = {}
    for name, message in [
        ("extra-size", "H3 simulation run is outside the prespecified grid"),
        ("duplicate", "H3 simulation grid contains a duplicate cell"),
        ("missing-mask-bin", "invalid H3 six-bit histogram"),
        ("changed-design", "H3 simulation schema or frozen design binding mismatch"),
    ]:
        altered = copy.deepcopy(runs)
        if name == "extra-size":
            altered["cells"][0]["matched_blocks"] = 61
        elif name == "duplicate":
            altered["cells"].append(altered["cells"][0])
        elif name == "missing-mask-bin":
            altered["cells"][0]["histogram"].pop()
        else:
            altered["design_sha256"] = "0" * 64
        refusal = execute(name, altered)
        assert refusal.returncode == 2 and not refusal.stdout
        assert refusal.stderr.strip() == message
        failures[name] = {"exit": 2, "error": message}

    summary = {"scope": "public_hypothetical_simulation_screen_only",
               "matched_block_sizes": 49, "complete_first_screened_size": 16,
               "component_point_in_both_examples": correlated["components"][0]["point"],
               "disjoint_failure_all_six": disjoint["all_six"],
               "correlated_all_six": correlated["all_six"],
               "point_ninety_all_six": by_size[13][1]["estimates"]["all_six"],
               "insufficient_replication_and_missing_cell_withheld_size": True,
               "independent_numerical_check": numerical_check, "refusals": failures}
    write(out / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


if __name__ == "__main__":
    main()

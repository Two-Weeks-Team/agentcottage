"""Derive masks and the level bound from raw synthetic block assumptions."""

from fractions import Fraction
from hashlib import sha256
from math import comb, sqrt
from pathlib import Path
from statistics import mean, stdev
import json
import runpy
import sys
from unittest.mock import patch

from scipy.stats import beta, t


CONTROLS = ((100, 100, 1), (100, 100, 1))
STEADY = (65, 85, 1)
SCENARIOS = {
    "rare-cost-null": ((65, 2005, 1), Fraction(1, 128), "rare_cost_spikes"),
    "all-boundary-shock": ((365, 385, 0), Fraction(1, 20), "all_boundary_spikes"),
}
ALPHA = Fraction(1, 20)
POWER_TARGET = Fraction(9, 10)
SIZES = range(12, 61)
APPROX_TOLERANCE = 2e-12


def read(folder, name):
    return json.loads((folder / f"{name}.json").read_bytes())


def contrasts(staffed):
    minutes, cost, quality = staffed
    return tuple(value for ctrl_minutes, ctrl_cost, ctrl_quality in CONTROLS
                 for value in (minutes - Fraction(4, 5) * ctrl_minutes, cost - ctrl_cost,
                               ctrl_quality - quality - Fraction(1, 20)))


def mask(n, spikes, low, high):
    significant = 0
    critical = t.ppf(.95, n - 1)
    for bit, (ordinary, shock) in enumerate(zip(low, high)):
        sample = [float(ordinary)] * (n - spikes) + [float(shock)] * spikes
        if mean(sample) + critical * stdev(sample) / sqrt(n) <= 0:
            significant |= 1 << bit
    return significant


def close(left, right):
    assert abs(left - right) <= APPROX_TOLERANCE, (left, right)


def verify_plot(renderer, replay, output, rows):
    witness = replay / "analytic-witness.json"
    with patch.object(sys, "argv", [str(renderer), str(witness), str(output)]):
        runpy.run_path(str(renderer), run_name="__main__")
    import matplotlib.pyplot as plt

    error, power = plt.gcf().axes
    assert list(error.lines[0].get_xdata()) == list(power.lines[0].get_xdata()) == list(SIZES)
    for left, sampled, right, row in zip(error.lines[0].get_ydata(), error.collections[0].get_offsets(),
                                         power.lines[0].get_ydata(), rows):
        close(left, row["null_no_spike"])
        assert sampled[0] == row["n"]
        close(sampled[1], row["rare_null_events"] / 10_000)
        close(right, row["power_cap"])
    assert list(error.lines[1].get_ydata()) == [.05, .05]
    assert list(power.lines[1].get_ydata()) == [.90, .90]
    return {"source_sha256": sha256(witness.read_bytes()).hexdigest(),
            "png_sha256": sha256((output / "h3-rare-tail.png").read_bytes()).hexdigest(),
            "series_rows_checked": len(rows)}


def main():
    replay, design, renderer, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    runs = read(replay, "mask-histograms")
    selection = read(replay, "cli-selection")
    assert (replay / "cli-exit.txt").read_text() == "0\n" and not (replay / "cli-stderr.log").stat().st_size
    assert runs["design_sha256"] == selection["design_sha256"] == sha256(design.read_bytes()).hexdigest()
    assert selection["runs_sha256"] == sha256((replay / "mask-histograms.json").read_bytes()).hexdigest()
    audit = selection["audit"]
    assert audit["grid_complete"] and audit["searched_sizes"] == len(SIZES)
    assert audit["nominal_first_size"] is audit["adjusted_first_size"] is None
    trials = audit["fixed_replicates_per_cell"]
    assert trials == 10_000
    counts = {(row["matched_blocks"], row["scenario"]): row["histogram"] for row in runs["cells"]}
    spikes = {row["matched_blocks"]: row for row in read(replay, "spike-histograms")}
    witness = read(replay, "analytic-witness")
    assert len(counts) == len(runs["cells"]) == 147 and len(spikes) == len(witness["sizes"]) == len(SIZES)
    plan = {row["id"]: row for row in json.loads(design.read_bytes())["scenarios"]}
    low = contrasts(STEADY)
    rows = []
    no_spike = 1 - SCENARIOS["rare-cost-null"][1]
    search_tail = float(ALPHA / len(SIZES))
    close(search_tail, audit["per_size_tail"])
    for n, reported, screen in zip(SIZES, witness["sizes"], audit["blocks"]):
        assert n == screen["matched_blocks"] == reported["matched_blocks"]
        assert not screen["eligible"] and not screen["incomplete_scenarios"]
        assert counts[(n, "steady-joint-power")] == [0] * 63 + [trials]
        assert mask(n, 0, low, low) == 63
        summary = {"n": n}
        null_counts = []
        for name, (shock, probability, count_field) in SCENARIOS.items():
            high = contrasts(shock)
            averages = [a * (1 - probability) + b * probability for a, b in zip(low, high)]
            null_mask = sum(1 << bit for bit, avg in enumerate(averages) if avg == 0)
            assert all(avg <= 0 for avg in averages) and null_mask == plan[name]["true_null_mask"]
            masks = [mask(n, k, low, high) for k in range(n + 1)]
            simulated = spikes[n][count_field]
            regenerated = [0] * 64
            exact_false_positive_mass = Fraction(0)
            assert len(simulated) == n + 1 and sum(simulated) == trials
            for k, (result, count) in enumerate(zip(masks, simulated)):
                regenerated[result] += count
                if result & null_mask:
                    exact_false_positive_mass += comb(n, k) * probability ** k * (1 - probability) ** (n - k)
            assert regenerated == counts[(n, name)]
            assert all((result & null_mask) in (0, null_mask) for result in masks)
            failures = sum(count for result, count in enumerate(regenerated) if result & null_mask)
            null_counts.append(failures)
            if name == "rare-cost-null":
                assert exact_false_positive_mass == no_spike ** n
                assert failures == reported["simulated_cost_null_false_positives"]
                summary.update(rare_null_events=failures, null_no_spike=float(exact_false_positive_mass))
            else:
                summary.update(all_boundary_events=failures, all_boundary_exact_error=float(exact_false_positive_mass))
        maximum = max(null_counts)
        close(screen["maximum_null_upper"], beta.ppf(1 - search_tail, maximum + 1, trials - maximum))
        close(screen["minimum_joint_power_lower"], beta.ppf(search_tail, trials, 1))
        assert beta.ppf(1 - float(ALPHA), maximum + 1, trials - maximum) > ALPHA
        cap = min(1, ALPHA / no_spike ** n)
        close(reported["null_probability_of_steady_record"], summary["null_no_spike"])
        close(reported["maximum_power_for_any_level_0_05_joint_test"], float(cap))
        rows.append({**summary, "power_cap": float(cap)})
    crossing = witness["minimum_size_for_necessary_power_condition"]
    assert ALPHA / no_spike ** (crossing - 1) < POWER_TARGET <= ALPHA / no_spike ** crossing
    figure = verify_plot(renderer, replay, output, rows)
    result = {"scope": "project_internal_synthetic_matched_block_arithmetic", "rows": rows,
              "cells": 147, "replicates_per_cell": trials, "total_trials": trials * len(counts),
              "cli_exit": 0, "nominal_first_size": None, "adjusted_first_size": None,
              "necessary_90_percent_crossing": crossing, "ideal_six_triple_no_spike": float(no_spike ** 6),
              "finite_n_power_cap_limit_unbounded_rare_cost_family": float(ALPHA), "figure": figure}
    (output / "first.json").write_text(json.dumps(result, sort_keys=True, separators=(",", ":")) + "\n")
    print(json.dumps({"12": rows[0], "60": rows[-1], "crossing": crossing,
                      "ideal_six_triple_no_spike": result["ideal_six_triple_no_spike"], "figure": figure}))


if __name__ == "__main__":
    main()

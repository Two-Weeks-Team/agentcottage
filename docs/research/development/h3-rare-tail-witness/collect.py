"""Check the fixed simulation against independent arithmetic and capture the size audit."""

from fractions import Fraction
from hashlib import sha256
from pathlib import Path
import json
import subprocess
import sys

import numpy as np
import scipy
from scipy.stats import binom, t

FIXTURES = Path(__file__).resolve().parents[2] / "h3-feasibility/src/tests/rare_cost_power"
MARKERS = {"MASKS": "mask-histograms", "SPIKES": "spike-histograms",
           "WITNESS": "analytic-witness", "SELECTION": "internal-selection"}


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode() + b"\n"


def digest(data):
    return sha256(data).hexdigest()


def theoretical_boundary(n, values, crit):
    passes = []
    for high in range(n + 1):
        sample = np.repeat(values, [n - high, high])
        upper = sample.mean() + crit * sample.std(ddof=1) / np.sqrt(n)
        if upper <= 0:
            passes.append(high)
    return passes


def main():
    binary, log, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    extracted = {}
    for line in log.read_text().splitlines():
        if line.startswith("H3_RARE_"):
            label, raw = line.removeprefix("H3_RARE_").split("\t", 1)
            assert label not in extracted
            extracted[label] = json.loads(raw)
    assert set(extracted) == MARKERS.keys()
    for label, name in MARKERS.items():
        (output / f"{name}.json").write_bytes(encode(extracted[label]))

    parameters = json.loads((FIXTURES / "parameters.json").read_bytes())
    assert scipy.__version__ == parameters["scipy"]
    design = FIXTURES / "design.json"
    runs = output / "mask-histograms.json"
    receipt = subprocess.run([str(binary), "audit-size-selection", str(design), digest(design.read_bytes()),
                              str(runs), digest(runs.read_bytes())], capture_output=True, timeout=20, check=False)
    (output / "cli-exit.txt").write_text(f"{receipt.returncode}\n")
    (output / "cli-stderr.log").write_bytes(receipt.stderr)
    (output / "cli-selection.json").write_bytes(receipt.stdout)
    assert receipt.returncode == 0 and not receipt.stderr
    assert json.loads(receipt.stdout)["audit"] == extracted["SELECTION"]

    actual = {(row["matched_blocks"], row["scenario"]): row["histogram"]
              for row in extracted["MASKS"]["cells"]}
    spikes = {row["matched_blocks"]: row for row in extracted["SPIKES"]}
    witness = {row["matched_blocks"]: row for row in extracted["WITNESS"]["sizes"]}
    assert len(actual) == 147 and len(spikes) == len(witness) == 49
    alpha = Fraction(1, 20)
    power_target = Fraction(9, 10)
    prob_no_shock = Fraction(127, 128)
    errors = []
    maximum_rate_error = 0.0
    for n in range(12, 61):
        crit = t.ppf(.95, n - 1)
        errors.append(abs(crit - parameters["critical_95"][str(n)]))
        for name, field, values, probability, failed_mask in (
            ("rare-cost-null", "rare_cost_spikes", [-15, 1905], 1/128, 45),
            ("all-boundary-shock", "all_boundary_spikes", [-1, 19], 1/20, 0),
        ):
            passed_counts = theoretical_boundary(n, values, crit)
            height = spikes[n][field]
            assert len(height) == n + 1 and sum(height) == 10_000
            events = sum(height[k] for k in passed_counts)
            regenerated = [0] * 64
            regenerated[63], regenerated[failed_mask] = events, 10_000 - events
            assert regenerated == actual[(n, name)]
            rate = sum(binom.pmf(k, n, probability) for k in passed_counts)
            difference = abs(events / 10_000 - rate)
            assert difference <= 6 * np.sqrt(rate * (1-rate) / 10_000) + 0.0001
            maximum_rate_error = max(difference, maximum_rate_error)
        assert actual[(n, "steady-joint-power")] == [0] * 63 + [10_000]
        exact_mass = prob_no_shock ** n
        assert abs(witness[n]["null_probability_of_steady_record"] - float(exact_mass)) < 2e-14
        assert abs(witness[n]["maximum_power_for_any_level_0_05_joint_test"] - float(alpha / exact_mass)) < 2e-14
        assert witness[n]["simulated_cost_null_false_positives"] == spikes[n]["rare_cost_spikes"][0]
    assert max(errors) < 1e-13
    minimum = extracted["WITNESS"]["minimum_size_for_necessary_power_condition"]
    assert alpha / prob_no_shock ** (minimum - 1) < power_target
    assert alpha / prob_no_shock ** minimum >= power_target
    summary = {"scope": "synthetic_rare_cost_witness_only", "sizes": 49, "scenarios": 3,
               "fixed_replicates_per_cell": 10_000, "total_trials": 1_470_000,
               "early": witness[12], "latest": witness[60],
               "minimum_size_for_necessary_power_condition": minimum,
               "independent_scipy": scipy.__version__, "maximum_critical_error": max(errors),
               "maximum_absolute_simulation_rate_difference": maximum_rate_error,
               "nominal_first_size": None, "adjusted_first_size": None}
    (output / "summary.json").write_bytes(encode(summary))
    print(encode(summary).decode().strip())


if __name__ == "__main__":
    main()

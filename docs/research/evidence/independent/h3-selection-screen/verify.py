"""Check the selected H3 fixture sizes using binomial tails at the decision thresholds."""

from hashlib import sha256
import json
from pathlib import Path
import sys

from scipy.stats import binom


def read(path):
    return json.loads(path.read_bytes())


def check(path):
    names = ("power-boundary", "null-boundary", "incomplete")
    design_path = path / "design.json"
    design = read(design_path)
    scenarios = {row["id"]: row for row in design["scenarios"]}
    design_pin = sha256(design_path.read_bytes()).hexdigest()
    sizes = list(range(12, 61))
    adjusted_tail = 0.05 / len(sizes)
    selections = {}
    checked = 0
    maximum_residual = 0.0

    for name in names:
        runs_path = path / f"{name}-runs.json"
        runs = read(runs_path)
        report = read(path / f"{name}-report.json")
        assert runs["design_sha256"] == report["design_sha256"] == design_pin
        assert report["runs_sha256"] == sha256(runs_path.read_bytes()).hexdigest()
        audit = report["audit"]
        by_cell = {(row["matched_blocks"], row["scenario"]): row["histogram"] for row in runs["cells"]}
        assert len(by_cell) == len(runs["cells"])
        assert audit["searched_sizes"] == len(sizes) and audit["per_size_tail"] == adjusted_tail
        assert [row["matched_blocks"] for row in audit["blocks"]] == sizes
        nominal, adjusted, complete = [], [], True

        for block in audit["blocks"]:
            size = block["matched_blocks"]
            deficits = []
            null_counts, alternative_counts = [], []
            for scenario in scenarios.values():
                name_ = scenario["id"]
                histogram = by_cell.get((size, name_))
                trials = None if histogram is None else sum(histogram)
                if trials is None or trials < 10_000:
                    deficits.append({"scenario": name_, "trials": trials})
                    continue
                if scenario["purpose"] == "boundary_null":
                    for bit in range(6):
                        if scenario["true_null_mask"] & (1 << bit):
                            null_counts.append((sum(n for mask, n in enumerate(histogram) if mask & (1 << bit)), trials))
                else:
                    assert scenario["purpose"] == "joint_power_alternative"
                    alternative_counts.append((histogram[63], trials))
            assert block["incomplete_scenarios"] == deficits
            if deficits:
                complete = False
                assert block["eligible"] is None and block["maximum_null_upper"] is None
                assert block["minimum_joint_power_lower"] is None
                continue

            # Invert only at the two fixed gates. This check never uses beta quantiles.
            null_tails = [float(binom.cdf(k, n, 0.05)) for k, n in null_counts]
            alt_tails = [float(binom.sf(k - 1, n, 0.9)) for k, n in alternative_counts]
            limiting_tail = max(null_tails + alt_tails)
            if limiting_tail <= 0.05:
                nominal.append(size)
            if limiting_tail <= adjusted_tail:
                adjusted.append(size)
            assert block["eligible"] == (limiting_tail <= adjusted_tail)
            worst_null_tail = max(float(binom.cdf(k, n, block["maximum_null_upper"])) for k, n in null_counts)
            worst_alt_tail = max(float(binom.sf(k - 1, n, block["minimum_joint_power_lower"])) for k, n in alternative_counts)
            maximum_residual = max(maximum_residual, abs(worst_null_tail - adjusted_tail), abs(worst_alt_tail - adjusted_tail))
            checked += len(null_tails) + len(alt_tails)

        assert audit["grid_complete"] == complete
        found = (min(nominal, default=None), min(adjusted, default=None)) if complete else (None, None)
        assert found == (audit["nominal_first_size"], audit["adjusted_first_size"])
        selections[name] = {"nominal": found[0], "adjusted": found[1], "grid_complete": complete}

    assert maximum_residual < 1e-9
    return {"scope": "fixed public synthetic binomial selection screen", "by_grid": selections,
            "criteria_checked_at_thresholds": checked, "adjusted_per_size_tail": adjusted_tail,
            "max_worst_bound_tail_residual": format(maximum_residual, ".12g")}


if __name__ == "__main__":
    print(json.dumps(check(Path(sys.argv[1])), sort_keys=True, indent=2))

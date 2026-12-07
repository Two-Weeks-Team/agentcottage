"""Render the exact and measured quantities of the synthetic rare-cost witness."""

from hashlib import sha256
from pathlib import Path
import json
import sys

import matplotlib
matplotlib.use("Agg")
matplotlib.rcParams["font.family"] = "DejaVu Sans"
import matplotlib.pyplot as plt
from matplotlib.ticker import PercentFormatter


def main():
    data, output = (Path(arg) for arg in sys.argv[1:])
    raw = data.read_bytes()
    rows = json.loads(raw)["sizes"]
    sizes = [row["matched_blocks"] for row in rows]
    figure, (error, power) = plt.subplots(1, 2, figsize=(10, 4.1), dpi=160, layout="constrained")
    figure.suptitle("A rare recovery cost can defeat both H3 design gates",
                    fontsize=16, fontweight="bold")
    error.plot(sizes, [row["null_probability_of_steady_record"] for row in rows],
               color="#195d76", label="Exact probability of no cost spike")
    error.scatter(sizes, [row["simulated_cost_null_false_positives"] / 10_000 for row in rows],
                  s=9, color="#9f411f", label="Simulated paired t false positive rate")
    error.axhline(.05, color="#475569", linestyle="--", label="5% error cap")
    error.set_title("Boundary-null error")
    power.plot(sizes, [row["maximum_power_for_any_level_0_05_joint_test"] for row in rows],
               color="#195d76", label="Maximum power with 5% error control")
    power.axhline(.9, color="#475569", linestyle="--", label="90% power target")
    power.set_title("Power bound under the same synthetic model pair")
    for ax in (error, power):
        ax.set(xlim=(12, 60), ylim=(0, 1), xlabel="Independent matched triples")
        ax.yaxis.set_major_formatter(PercentFormatter(1, decimals=0))
        ax.spines[["right", "top"]].set_visible(False)
        ax.grid(axis="y", alpha=.22)
        ax.legend(loc="center", fontsize=8, frameon=False)
    png = output / "h3-rare-tail.png"
    figure.savefig(png, metadata={"Software": "Matplotlib 3.10.8"})
    receipt = {"scope": "public_synthetic_rare_cost_witness",
               "witness_sha256": sha256(raw).hexdigest(), "png_sha256": sha256(png.read_bytes()).hexdigest()}
    (output / "figure-evidence.json").write_text(json.dumps(receipt, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()

"""Render the two measured calculations from the synthetic summary."""

import json
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.ticker import PercentFormatter


def main():
    if matplotlib.__version__ != "3.10.8":
        raise SystemExit("figure replay requires Matplotlib 3.10.8")
    source, output = map(Path, sys.argv[1:])
    summary = json.loads(source.read_bytes())
    assert summary["scope"] == "public_hypothetical_simulation_screen_only"
    common = summary["component_point_in_both_examples"]
    first = summary["correlated_all_six"]
    second = summary["disjoint_failure_all_six"]
    fig, axis = plt.subplots(figsize=(7.8, 4.5), layout="constrained")
    fig.suptitle("The same marginal rates can hide low joint power",
                 fontsize=17, fontweight="bold", color="#152537")
    axis.set_title("Two hypothetical 10,000-replicate H3 profiles", fontsize=11, pad=13)
    width = 0.27
    individual = axis.bar([-width / 2, 1 - width / 2], [common, common],
                          width=width, color="#c4d4e2", label="Each component")
    joint = axis.bar([width / 2, 1 + width / 2], [first["point"], second["point"]],
                     width=width, color="#266d65", label="All six in one replicate")
    axis.axhline(0.9, color="#8f421e", linestyle="--", linewidth=1.2, label="90% power target")
    for bars, color in [(individual, "#17293c"), (joint, "white")]:
        for bar in bars:
            height = bar.get_height()
            axis.text(bar.get_x() + width / 2, height - 0.095, f"{height:.0%}", ha="center",
                      color=color, fontsize=13, fontweight="bold")
    axis.set_ylim(0, 1.03)
    axis.set_xticks([0, 1], ["Failures occur together", "Failures occur across components"])
    axis.set_ylabel("Share of simulated replicates")
    axis.set_yticks([0, 0.25, 0.5, 0.75, 1])
    axis.yaxis.set_major_formatter(PercentFormatter(1))
    axis.set_axisbelow(True)
    axis.grid(axis="y", color="#e4ebef")
    axis.spines[["right", "top", "left"]].set_visible(False)
    axis.tick_params(length=0)
    axis.legend(loc="upper center", bbox_to_anchor=(0.5, -0.13),
                frameon=False, ncols=3, fontsize=8.5)
    fig.savefig(output, dpi=170)


if __name__ == "__main__":
    main()

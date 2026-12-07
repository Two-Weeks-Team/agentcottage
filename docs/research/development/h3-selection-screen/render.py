"""Render decision thresholds from the retained public probe summary."""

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
    assert summary["scope"] == "public_development_histograms"
    fig, (power, null) = plt.subplots(1, 2, figsize=(8.5, 3.9), layout="constrained")
    fig.suptitle("H3 screen after searching 49 sizes", fontsize=17, fontweight="bold")
    fig.supxlabel("Prespecified synthetic counts, 10,000 draws per scenario", fontsize=9)
    profiles = [
        (power, "Joint power lower bound", 0.90, "90% required",
         ["12 blocks", "13 blocks"],
         [row["minimum_joint_power_lower"] for row in summary["power_boundary"]], False),
        (null, "False-positive upper bound", 0.05, "5% maximum",
         ["350 successes", "440 successes"],
         [summary["power_boundary"][0]["maximum_null_upper"],
          summary["null_boundary"]["maximum_null_upper"]], True),
    ]
    for axis, title, target, label, ticks, rates, upper in profiles:
        axis.set_title(title, fontsize=11, pad=12)
        axis.axhline(target, color="#596575", linestyle="--", linewidth=1.2, label=label)
        axis.set_xticks(range(len(rates)), ticks)
        axis.set_xlim(-0.4, len(rates) - 0.6)
        span = max([target, *rates]) - min([target, *rates])
        axis.set_ylim(min([target, *rates]) - span * 0.45, max([target, *rates]) + span * 0.7)
        axis.yaxis.set_major_formatter(PercentFormatter(1))
        for index, rate in enumerate(rates):
            passed = rate <= target if upper else rate >= target
            color = "#126e61" if passed else "#a14422"
            axis.scatter(index, rate, s=65, color=color, zorder=3)
            axis.annotate(f"{rate:.2%}", (index, rate), xytext=(0, 9),
                          textcoords="offset points", ha="center", color=color)
        axis.spines[["right", "top"]].set_visible(False)
        axis.legend(loc="upper left", frameon=False, fontsize=8)
    fig.savefig(output, dpi=170)


if __name__ == "__main__":
    main()

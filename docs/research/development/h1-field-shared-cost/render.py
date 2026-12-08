"""Render conditional examples of frame-level preparation accounting."""

from fractions import Fraction
import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def percentages(row):
    candidate_low, candidate_high = row["candidate"]
    broadcast_low, broadcast_high = row["broadcast"]
    return [float(100 * (1 - Fraction(candidate_high, broadcast_low))),
            float(100 * (1 - Fraction(candidate_low, broadcast_high)))]


def render(source, output):
    summary = json.loads(source.read_bytes())
    rows = summary["cases"]
    biased = summary["heterogeneous"]
    missing = float(100 * Fraction(biased["omitting_overhead_on_ten_known"]))
    reweighted = float(100 * Fraction(biased["charging_whole_overhead_per_sampled_cluster_on_eight_known"]))
    display = [
        ("Eight preparation calls", percentages(rows["eight_known"]), "Meets"),
        ("Ten preparation calls", percentages(rows["ten_known"]), "Misses"),
        ("Eight to ten possible calls", percentages(rows["two_missing_slots"]), "Inconclusive"),
        ("Omit ten preparation calls", [missing, missing], "Incorrect estimate"),
        ("Weight eight preparation calls again", [reweighted, reweighted], "Incorrect estimate"),
    ]
    colors = {"Meets": "#245f67", "Misses": "#8e482e", "Inconclusive": "#876c3a", "Incorrect estimate": "#666c7a"}
    fig, ax = plt.subplots(figsize=(9.8, 5.0), facecolor="#f7f9f8")
    ax.set_facecolor("#f7f9f8")
    fig.text(0.07, 0.91, "Frame-level preparation changes the savings verdict", fontsize=18, weight="bold", color="#163346")
    fig.text(0.07, 0.84, "Synthetic four-cluster examples with one sampled cluster", fontsize=10.5, color="#476477")
    ax.axvline(30, color="#284757", linestyle="--", linewidth=1.3)
    for index, (_, bounds, status) in enumerate(display):
        low, high = bounds
        ax.plot(bounds, [index, index], color=colors[status], marker="o", markersize=5, linewidth=2.6)
        value = f"{low:.2f}%" if low == high else f"{low:.2f}% to {high:.2f}%"
        ax.text(43, index, f"{value}   {status}", va="center", fontsize=9, color=colors[status])
    ax.set_yticks(range(len(display)), [label for label, _, _ in display], fontsize=9, color="#163346")
    ax.set_xlim(2, 69)
    ax.set_ylim(len(display) - 0.5, -0.5)
    ax.set_xticks([10, 20, 30, 40], ["10%", "20%", "30%", "40%"])
    ax.set_xlabel("Savings against broadcast", color="#163346")
    ax.tick_params(axis="y", length=0)
    for name in ("top", "right", "left"):
        ax.spines[name].set_visible(False)
    fig.subplots_adjust(left=0.33, right=0.965, top=0.76, bottom=0.18)
    fig.text(0.07, 0.045, "The dashed line marks the existing 30% criterion. The chart uses modeled costs only.",
             fontsize=9, color="#476477")
    fig.savefig(output, dpi=150, metadata={"Software": "AgentCottage development replay"})
    plt.close(fig)


if __name__ == "__main__":
    render(Path(sys.argv[1]), Path(sys.argv[2]))

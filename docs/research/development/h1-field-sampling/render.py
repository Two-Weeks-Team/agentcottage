"""Render only development sample bounds from the pinned report."""

from fractions import Fraction
import json
from pathlib import Path
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def percentage(value):
    return float(Fraction(value) * 100)


def render(path, output):
    data = json.loads(path.read_bytes())
    assert data["empirical_primary_credit"] == 0
    entries = (
        ("favorable_point_known_uncertainty", "1 of 26 sampled, point above threshold", "#1f5773"),
        ("informative_sample_bound", "250 of 1,000 sampled, informative bound", "#077857"),
        ("census_equality", "Complete census at threshold", "#077857"),
        ("no_proof_census", "Complete census with total proof loss", "#a14028"),
    )
    figure, axis = plt.subplots(figsize=(8.4, 4.2))
    for position, (key, label, color) in enumerate(entries):
        row = data["literals"][key]
        low, high, point = [percentage(row[name]) for name in ("savings_lower", "savings_upper", "point_savings")]
        axis.hlines(position, low, high, linewidth=2.4, color=color)
        axis.vlines((low, high), position - 0.065, position + 0.065, color=color, linewidth=1.4)
        axis.scatter(point, position, c=color, s=34, zorder=3)
    axis.set_xlim(-4, 101)
    axis.set_ylim(-0.57, len(entries) - 0.44)
    axis.invert_yaxis()
    axis.set_yticks(range(len(entries)), [label for _, label, _ in entries])
    axis.axvline(30, linestyle=(0, (4, 3)), color="#5f6670", linewidth=1)
    axis.text(32.5, -0.43, "30% threshold", fontsize=9, color="#4c5159")
    axis.set_xlabel("Addressed-contact savings (%)")
    axis.grid(axis="x", color="#e1e6ee", linewidth=0.7)
    axis.set_axisbelow(True)
    axis.spines[["top", "right", "left"]].set_visible(False)
    axis.tick_params(axis="y", length=0)
    figure.suptitle("H1 cost bounds on disclosed synthetic workloads", fontsize=14, fontweight="semibold",
                    x=0.04, y=0.955, ha="left")
    figure.text(0.04, 0.06, "Whiskers show separate one-sided bounds or exact census values. Zero field observations.",
                fontsize=9, color="#4c5159")
    figure.subplots_adjust(left=0.39, right=0.96, top=0.83, bottom=0.22)
    figure.savefig(output, dpi=160, metadata={"Software": "AgentCottage development evidence"})
    plt.close(figure)


if __name__ == "__main__":
    render(*(Path(arg) for arg in sys.argv[1:]))

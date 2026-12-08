"""Render representative intervals from the synthetic timing replay."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def render(source, output):
    data = json.loads(source.read_bytes())
    cases = {row["case"]: row for row in data["cases"]}
    labels = {
        "bounded_before": "Claim before cutoff",
        "overlapping_boundary": "Claim straddles cutoff",
        "exact_at": "Claim at cutoff",
        "observed_close_at": "Complete capture closes at or after cutoff",
        "long_close_incomplete": "Incomplete capture closes after cutoff",
    }
    colors = {"delivered": "#286575", "unresolved": "#9a5d17", "timeout": "#744d75"}
    fig, ax = plt.subplots(figsize=(9.6, 4.25), facecolor="#f7f7fa")
    ax.set_facecolor("#f7f7fa")
    fig.text(0.06, 0.91, "A charged registry contact can have unresolved timing", color="#193447",
             fontsize=17, weight="bold")
    fig.text(0.06, 0.84, "Five synthetic examples with one verified fixture charge per row", color="#42576a",
             fontsize=10)
    ax.axvline(data["cutoff_synthetic_units"], color="#324957", linestyle="--", linewidth=1.4)
    for y, case in enumerate(labels):
        row = cases[case]
        start, stop = row["dispatch_time"]
        earliest, latest = row["event"]["time"]
        low, high = earliest - stop, latest - start
        status = row["disposition"]
        ax.plot((low, high), (y, y), color=colors[status], marker="o", markersize=5, linewidth=3)
        ax.text(108, y, status.capitalize(), va="center", color=colors[status], fontsize=10)
    ax.set_yticks(range(len(labels)), labels.values(), fontsize=9)
    ax.set_xticks([88, 92, 96, 100, 104, 108])
    ax.set_xlim(86, 116)
    ax.set_ylim(len(labels) - 0.5, -0.6)
    ax.tick_params(axis="y", length=0)
    ax.set_xlabel("Possible elapsed time from dispatch, synthetic units", color="#193447")
    for name in ("left", "right", "top"):
        ax.spines[name].set_visible(False)
    fig.subplots_adjust(left=0.36, right=0.96, top=0.76, bottom=0.19)
    fig.text(0.06, 0.047, "The dashed line marks the half-open cutoff at 100. No physical timing was measured.",
             fontsize=9, color="#42576a")
    fig.savefig(output, dpi=150, metadata={"Software": "AgentCottage development replay"})
    plt.close(fig)


if __name__ == "__main__":
    render(Path(sys.argv[1]), Path(sys.argv[2]))

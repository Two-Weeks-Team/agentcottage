"""Render the synthetic decision boundary for offline closure."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

from replay import cases


def render(source, output):
    grades = json.loads(source.read_bytes())["cases"]
    records = {name: record for name, _, record in cases()}
    shown = {
        "durable_cancel": "Proven cancellation",
        "late_terminal": "Closure observed after restoration",
        "overlapping_restore": "Closure overlaps restoration",
        "committed_with_pending_terminal": "Pending closure with committed start",
    }
    fig, ax = plt.subplots(figsize=(9.8, 4.9), facecolor="#f8f9fa")
    ax.set_facecolor("#f8f9fa")
    fig.text(0.07, 0.92, "Offline closure must precede route restoration", fontsize=18, weight="bold", color="#193447")
    fig.text(0.07, 0.84, "Four synthetic terminal and journal records", fontsize=10.5, color="#435a6d")
    colors = {"submitted": "#4c6578", "terminal": "#9d5a28", "restored": "#5b7394", "journal": "#29615c"}
    ax.axvspan(30, 31, color="#5b7394", alpha=0.09)
    for index, (name, label) in enumerate(shown.items()):
        observed = records[name]
        grade = grades[name]["disposition"]
        statuses = {"qualified_fixture": "Qualified fixture", "await_reconciliation": "Reconcile", "halt_committed_start": "Halt, start retained"}
        ax.text(44, index, statuses[grade], fontsize=9.4, va="center", color="#193447")
        slots = {"submitted": observed["submitted"], "terminal": observed["terminal"]["recorded"] if observed["terminal"] else None,
                 "restored": observed["restored"], "journal": observed["observation"]["recorded"]}
        for phase, bounds in slots.items():
            if bounds:
                offset = -0.09 if phase == "terminal" else 0.06 if phase == "restored" else 0
                ax.plot(bounds, [index + offset] * 2, marker="o", linewidth=2.3, markersize=4,
                        color=colors[phase], label=phase.capitalize() if index == 0 else None)
    ax.set_yticks(range(len(shown)), shown.values(), fontsize=8.9, color="#193447")
    ax.set_ylim(len(shown) - 0.65, -0.5)
    ax.set_xlim(12, 59)
    ax.set_xticks([15, 20, 25, 30, 35, 40])
    ax.set_xlabel("Assigned synthetic event time", color="#193447")
    ax.tick_params(axis="y", length=0)
    ax.legend(loc="upper center", bbox_to_anchor=(0.5, -0.23), ncol=4, frameon=False, fontsize=9)
    for side in ("top", "right", "left"):
        ax.spines[side].set_visible(False)
    fig.subplots_adjust(left=0.32, right=0.96, top=0.76, bottom=0.25)
    fig.text(0.07, 0.04, "Journal evidence is separate from transport. These fixtures issue no start and make no device changes.",
             fontsize=9, color="#435a6d")
    fig.savefig(output, dpi=150, metadata={"Software": "AgentCottage development replay"})
    plt.close(fig)


if __name__ == "__main__":
    render(Path(sys.argv[1]), Path(sys.argv[2]))

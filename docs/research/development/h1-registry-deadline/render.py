"""Render addressed contacts on the five disclosed registry timing fixtures."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def render(source, output):
    data = json.loads(source.read_bytes())["cases"]
    names = ("all_before", "three_at", "four_after", "balanced_late", "all_late")
    labels = ("All before", "3-route root\nat cutoff", "4-route root\nafter cutoff", "One of each\nnot in time", "All not\nin time")
    contacts = [data[name]["charges"]["frozen_r21"] for name in names]
    candidate = {data[name]["charges"]["candidate"] for name in names}
    broadcast = {data[name]["charges"]["frozen_schedule_broadcast"] for name in names}
    assert len(candidate) == len(broadcast) == 1
    background, ink, muted = "#f6f7fa", "#142b3b", "#415869"
    fig, ax = plt.subplots(figsize=(9.4, 4.4), facecolor=background)
    ax.set_facecolor(background)
    fig.text(0.07, 0.91, "A registry cutoff changes the frozen selective cost", fontsize=19, color=ink, weight="bold")
    fig.text(0.07, 0.84, "Disclosed timing sensitivity   ·   Same 12 roots and ordinary reply bytes", fontsize=10.5, color=muted)
    ax.bar(range(len(labels)), contacts, width=0.57, color="#377a92", zorder=3, label="Frozen R2.1 selective")
    ax.axhline(next(iter(candidate)), color="#943f36", linestyle="--", zorder=4, label="Candidate, 18")
    ax.axhline(next(iter(broadcast)), color="#233f56", linestyle=":", zorder=4, label="Frozen schedule broadcast, 26")
    for index, value in enumerate(contacts):
        inside = value < next(iter(candidate))
        ax.text(index, value - 1.65 if inside else value + 0.51, str(value), ha="center", fontsize=10,
                color="white" if inside else ink)
    ax.set_xticks(range(len(labels)), labels, color=ink)
    ax.set_ylabel("Charged addressed contacts", color=ink)
    ax.set_ylim(0, 33)
    ax.set_yticks([0, 8, 16, 24, 32], ["0", "8", "16", "24", "32"], color=ink)
    ax.set_axisbelow(True)
    ax.grid(axis="y", alpha=0.23)
    for name in ("top", "right"):
        ax.spines[name].set_visible(False)
    ax.legend(frameon=False, loc="upper center", bbox_to_anchor=(0.5, -0.18), ncol=3, fontsize=9)
    fig.subplots_adjust(left=0.095, right=0.965, top=0.78, bottom=0.24)
    fig.text(0.07, 0.032, "Four registry attempts per scenario   ·   12/12 exact sources per executed arm   ·   Zero field credit",
             fontsize=9, color=muted)
    fig.savefig(output, dpi=160, metadata={"Software": "AgentCottage development replay"})
    plt.close(fig)


if __name__ == "__main__":
    render(Path(sys.argv[1]), Path(sys.argv[2]))

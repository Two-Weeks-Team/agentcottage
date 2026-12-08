"""Plot the matching target read-backs and different fixture write histories."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def render(source, output):
    rows = {row["id"]: row for row in json.loads(source.read_bytes())["cases"]}
    choices = {
        "preexisting_only": "No assigned write",
        "same_bytes_write": "Assigned write to day 81",
        "wrong_write_then_restore": "Assigned write to day 80, then restore",
    }
    fig, ax = plt.subplots(figsize=(9.8, 4.3), facecolor="#fafaf7")
    ax.set_facecolor("#fafaf7")
    fig.text(0.07, 0.89, "Identical read-backs, different write histories", fontsize=20, weight="bold", color="#183446")
    fig.text(0.07, 0.81, "Three disposable local fixtures selected day 81", fontsize=11, color="#456274")
    for y, name in enumerate(choices):
        row = rows[name]
        ax.plot((0, 3), (y, y), color="#b0b5b2", linewidth=1.6, zorder=1)
        for x, step in ((0, "initial_read"), (3, "final_read")):
            observed = row["available_evidence"][step]
            ax.scatter((x,), (y,), s=70, color="#1c5f71", zorder=2)
            ax.text(x, y - 0.22, f'Day {observed["day"]}', ha="center", va="center", color="#183446", fontsize=9)
        for event in row["available_evidence"]["events"]:
            assigned = event["scope"] == row["scope"]
            x = event["ordinal"]
            color = "#8e4533" if assigned else "#596841"
            ax.scatter((x,), (y,), marker="s", s=90, color=color, zorder=3)
            role = "Assigned" if assigned else "Other attempt"
            ax.text(x, y - 0.22, f'{role} · {event["witnessed_bytes"]["day"]}', ha="center", va="center", color=color, fontsize=9)
    ax.set_ylim(2.45, -0.6)
    ax.set_xlim(-0.25, 3.25)
    ax.set_yticks(range(len(choices)), list(choices.values()), fontsize=9, color="#183446")
    ax.set_xticks([0, 1, 2, 3], ["Initial read", "First write slot", "Second write slot", "Final read"], fontsize=9, color="#183446")
    ax.tick_params(length=0)
    for spine in ax.spines.values():
        spine.set_visible(False)
    fig.subplots_adjust(left=0.315, right=0.94, top=0.73, bottom=0.18)
    fig.text(0.07, 0.044, "Local read-back preserves target bytes. The separate fixture trace records which attempt wrote them.",
             fontsize=8.9, color="#456274")
    fig.savefig(output, dpi=150, metadata={"Software": "AgentCottage development replay"})
    plt.close(fig)


if __name__ == "__main__":
    render(Path(sys.argv[1]), Path(sys.argv[2]))

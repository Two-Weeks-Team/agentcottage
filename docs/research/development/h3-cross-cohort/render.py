"""Plot preserved denominators and cross-cohort linkage dispositions."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def render(source, output):
    records = json.loads(source.read_bytes())["cases"]
    examples = {
        "disjoint": "Disjoint fixture",
        "renamed_overlap": "Same subject, different aliases",
        "within_confirmation_repeat": "Repeat within confirmation",
        "overlap_and_missing": "Overlap plus a missing link",
        "overlap_and_conflicting_row": "Overlap plus a disputed link",
        "unmatched_episode": "Extra unassigned link",
        "foreign_plan": "Wrong plan digest",
        "foreign_namespace": "Wrong comparison namespace",
    }
    text_labels = {"disjoint_fixture": "Disjoint fixture", "known_repeat": "Repeat retained", "unresolved": "Unresolved"}
    ink = {"disjoint_fixture": "#235b60", "known_repeat": "#934730", "unresolved": "#564e68"}
    fig, ax = plt.subplots(figsize=(9.8, 5.4), facecolor="#f7f8f7")
    ax.set_facecolor("#f7f8f7")
    fig.text(0.07, 0.92, "Distinct aliases can still refer to the same operator", fontsize=17, weight="bold", color="#163446")
    fig.text(0.07, 0.86, "Synthetic linkage controls with a fixed 36-episode confirmation structure", fontsize=10, color="#3e5666")
    ymax = len(examples)
    for y, key in enumerate(examples):
        row = records[key]
        count, assigned = row["confirmation_matched_episodes"], row["confirmation_assigned"]["episodes"]
        state = row["disposition"]
        ax.barh(y, assigned, color="#e2e6e2", height=0.50)
        ax.barh(y, count, color=ink[state], height=0.50)
        ax.text(38, y, f"{count}/{assigned}   {text_labels[state]}", va="center", color=ink[state], fontsize=9)
    ax.set_ylim(ymax - 0.5, -0.5)
    ax.set_xlim(0, 56)
    ax.set_yticks(range(ymax), examples.values(), fontsize=9, color="#163446")
    ax.set_xticks([0, 12, 24, 36])
    ax.set_xlabel("Fixture episodes joined to linkage evidence", color="#163446")
    ax.tick_params(axis="y", length=0)
    for name in ("top", "right", "left"):
        ax.spines[name].set_visible(False)
    fig.subplots_adjust(left=0.30, right=0.96, top=0.78, bottom=0.16)
    fig.text(0.07, 0.041, "The same 18 pilot episodes stay assigned. No people or feasibility outcomes were observed.", fontsize=9, color="#3e5666")
    fig.savefig(output, dpi=150, metadata={"Software": "AgentCottage development replay"})
    plt.close(fig)


if __name__ == "__main__":
    render(Path(sys.argv[1]), Path(sys.argv[2]))

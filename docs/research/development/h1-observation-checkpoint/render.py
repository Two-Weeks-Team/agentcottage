"""Show which synthetic checkpoint outcomes admit a current comparison."""

import argparse
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")

import matplotlib.pyplot as plt


def render(first, audit, output):
    scenarios = json.loads(first.read_bytes())["cases"]
    scenarios.update(json.loads(audit.read_bytes())["cases"])
    rows = (
        ("recorded_first", "Recorded capture committed before opening"),
        ("same_scope_substitution", "Different capture offered under first pin"),
        ("two_distinct_before_score", "Two capture digests before score opening"),
        ("later_conflict_keeps_first_replay", "Conflicting receipt after score opening"),
        ("validly_signed_rewrite", "Signed revision changes witnessed prefix"),
        ("retrospective_without_current_history", "Audit has no current history"),
        ("independently_pinned_alternate_first", "Empty registry independently committed first"),
    )
    plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 11})
    fig, ax = plt.subplots(figsize=(11, 4.4), dpi=170)
    fig.subplots_adjust(left=0.08, right=0.95, top=0.77, bottom=0.18)
    fig.suptitle("Keep the first replay visible when a later record conflicts",
                 x=0.08, ha="left", y=0.94, fontsize=16, fontweight="bold")
    fig.text(0.08, 0.85, "Disclosed synthetic cases · candidate contacts versus 26 broadcast contacts",
             color="#405263")
    ax.set_xlim(0, 1)
    ax.set_ylim(7.1, -0.8)
    ax.axis("off")
    ax.text(0, -0.48, "Checkpoint scenario", weight="bold")
    ax.text(0.60, -0.48, "First replay", weight="bold")
    ax.text(0.79, -0.48, "Current comparison", weight="bold")
    for index, (name, label) in enumerate(rows):
        row = scenarios[name]
        first_count, current = row["first_candidate"], row["current_candidate"]
        broadcast = (row["first_replay"] or {}).get("broadcast")
        ax.axhline(index + 0.46, color="#d5dee6", lw=0.7)
        ax.text(0, index, label, va="center")
        ax.text(0.60, index, "Unavailable" if first_count is None else f"{first_count} vs {broadcast}",
                va="center", color="#405263")
        ax.text(0.79, index, "Withheld" if current is None else f"{current} vs {broadcast}", va="center",
                color="#9e4228" if current is None else "#275b80")
    fig.text(0.08, 0.075, "The separately committed empty registry is a capture-completeness counterexample.",
             color="#405263", fontsize=10)
    fig.savefig(output, metadata={"Software": "AgentCottage development evidence"})
    plt.close(fig)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("audit", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    render(args.first, args.audit, args.output)

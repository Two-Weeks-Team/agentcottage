"""Render signed-read qualification and comparative disposition on disclosed fixtures."""

import argparse
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")

import matplotlib.pyplot as plt


def render(source, output):
    rows = json.loads(source.read_bytes())["cases"]
    shown = (
        ("fresh_quiet_read", "New challenge, same history bytes"),
        ("same_read_replayed_in_new_audit", "Earlier response reused in a new audit"),
        ("expired_at_half_open_boundary", "Audit reaches the expiry second"),
        ("different_bytes_with_known_safety_failure", "Provided history diverges from signed read"),
        ("fresh_read_reports_an_actual_fixture_conflict", "Verified read reports conflicting history"),
        ("misreporting_reader_signs_stale_prefix", "Reader freshly signs a stale prefix"),
    )
    plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 11})
    fig, ax = plt.subplots(figsize=(11.2, 4.25), dpi=170)
    fig.subplots_adjust(left=0.08, right=0.95, top=0.75, bottom=0.20)
    fig.suptitle("A fresh read receipt binds the audit request to exact history",
                 x=0.08, ha="left", y=0.94, fontsize=16, fontweight="bold")
    fig.text(0.08, 0.855, "Disclosed synthetic controls · current candidate contacts versus 26 broadcast contacts",
             color="#405263")
    ax.set_xlim(0, 1)
    ax.set_ylim(6.2, -0.8)
    ax.axis("off")
    ax.text(0, -0.48, "Audit case", weight="bold")
    ax.text(0.57, -0.48, "Read receipt", weight="bold")
    ax.text(0.78, -0.48, "Current comparison", weight="bold")
    for index, (name, label) in enumerate(shown):
        row = rows[name]
        current = row["current_candidate"]
        broadcast = (row["first_replay"] or {}).get("broadcast")
        ax.axhline(index + 0.47, color="#d5dee6", lw=0.7)
        ax.text(0, index, label, va="center")
        ax.text(0.57, index, "Verified" if row["read_verified"] else "Refused", va="center",
                color="#285c82" if row["read_verified"] else "#984429")
        ax.text(0.78, index, "Withheld" if current is None else f"{current} vs {broadcast}",
                va="center", color="#984429" if current is None else "#285c82")
    fig.text(0.08, 0.075, "A trusted reader's signed stale prefix still passes in this counterexample.",
             color="#405263", fontsize=10)
    fig.savefig(output, metadata={"Software": "AgentCottage development evidence"})
    plt.close(fig)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    render(args.report, args.output)

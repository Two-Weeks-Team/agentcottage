"""Render the charged-contact matrix from the audited development profile rows."""

import csv
import json
import sys
from collections import defaultdict
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.colors import ListedColormap


def main():
    if matplotlib.__version__ != "3.10.8":
        raise SystemExit("figure replay requires Matplotlib 3.10.8")
    captures, destination = map(Path, sys.argv[1:])
    groups = defaultdict(list)
    for profile_path in sorted(captures.glob("role-*/profile.jsonl")):
        for line in profile_path.read_text().splitlines():
            row = json.loads(line)
            assert row["candidate_source_exact"] == row["broadcast_source_exact"] == 12
            assert row["broadcast"] == 26
            misses = 5 if row["profile"] == "no-proof" else int(row["profile"], 2).bit_count()
            groups[misses, row["extra"]].append(row)
    assert sum(map(len, groups.values())) == 204
    labels = ["0", "1", "2", "3", "4", "No proof"]
    values, passed = [], []
    with destination.with_suffix(".tsv").open("w", newline="") as stream:
        report = csv.writer(stream, delimiter="\t", lineterminator="\n")
        report.writerow(["first_proof_misses", "added_contacts", "candidate", "broadcast", "profiles", "margin"])
        for misses, label in enumerate(labels):
            numbers, cell_passed = [], []
            for extra in range(4):
                profiles = groups[misses, extra]
                total, = {row["candidate"] for row in profiles}
                margin, = {row["margin"] for row in profiles}
                assert len(profiles) in (3, 12, 18)
                report.writerow([label, extra, total, 26, len(profiles), int(margin)])
                numbers.append(total)
                cell_passed.append(int(margin))
            values.append(numbers)
            passed.append(cell_passed)

    fig, ax = plt.subplots(figsize=(7.4, 5.6), layout="constrained")
    fig.suptitle("H1 charged contacts under proof loss", fontsize=17, fontweight="bold", color="#182638")
    ax.set_title("Schedule-only broadcast used 26 contacts in every cell", fontsize=11, pad=12)
    ax.imshow(passed, cmap=ListedColormap(["#f7e6dd", "#d5eee5"]), vmin=0, vmax=1, aspect="auto")
    for y, numbers in enumerate(values):
        for x, number in enumerate(numbers):
            verdict = "Meets gate" if passed[y][x] else "Over budget"
            ax.text(x, y - 0.1, str(number), ha="center", va="center", fontsize=16,
                    fontweight="bold", color="#182638")
            ax.text(x, y + 0.19, verdict, ha="center", va="center", fontsize=8, color="#35485c")
    ax.set_xticks(range(4), [str(x) for x in range(4)])
    ax.set_yticks(range(6), labels)
    ax.set_xlabel("Assigned preparation and relay contacts", labelpad=9)
    ax.set_ylabel("Missing first proof replies", labelpad=10)
    ax.tick_params(length=0)
    ax.set_xticks([x - 0.5 for x in range(1, 4)], minor=True)
    ax.set_yticks([x - 0.5 for x in range(1, 6)], minor=True)
    ax.grid(which="minor", color="white", linewidth=2)
    ax.tick_params(which="minor", length=0)
    for edge in ax.spines.values():
        edge.set_visible(False)
    ax.text(0, -0.18, "30% gate: ≤18 contacts. Both arms exact on 12/12 synthetic roots.",
            transform=ax.transAxes, fontsize=9, color="#35485c")
    fig.savefig(destination.with_suffix(".png"), dpi=170)


if __name__ == "__main__":
    main()

"""Render the observed fixture matrix with its separate arithmetic headroom."""

import argparse
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
from matplotlib.colors import ListedColormap  # noqa: E402


def render(source, output):
    patterns = {row["coverage"]: row for row in json.loads(source.read_bytes())["patterns"]}
    labels = ("00", "01", "10", "11")
    matrix = [[patterns[left + right] for right in labels] for left in labels]
    plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": "#1a3047"})
    figure, axis = plt.subplots(figsize=(9.2, 6.2))
    figure.subplots_adjust(left=0.19, right=0.94, bottom=0.21, top=0.75)
    figure.text(0.09, 0.91, "H1 | Contacts under all proof combinations", fontsize=19, weight="bold")
    figure.text(0.09, 0.85, "Single-relay Python development fixture. Fixed denominator 26, budget cap 18.", fontsize=11)
    axis.imshow([[int(row["threshold_met"]) for row in line] for line in matrix],
                cmap=ListedColormap(["#edf2f6", "#cae9d9"]), vmin=0, vmax=1, aspect="auto")
    for y, line in enumerate(matrix):
        for x, row in enumerate(line):
            axis.text(x, y - 0.07, str(row["candidate_units"]), va="center", ha="center", size=15, weight="bold")
            extra = row["additional_allowed_contacts"]
            caption = "over budget" if extra is None else f"+{extra} contacts allowed"
            axis.text(x, y + 0.21, caption, va="center", ha="center", size=9, color="#35526a")
    axis.set(xticks=range(4), yticks=range(4), xticklabels=labels, yticklabels=labels,
             xlabel="Proof on the two four-route roots", ylabel="Proof on the two three-route roots")
    axis.tick_params(length=0)
    for spine in axis.spines.values():
        spine.set_visible(False)
    figure.text(0.09, 0.11, "1 = proof retained, 0 = omitted. All 12 source decisions match in each cell.", fontsize=10)
    figure.text(0.09, 0.065, "Extra contacts are integer headroom. Equal enumeration provides no pattern frequencies.", fontsize=9)
    figure.savefig(output, dpi=160, facecolor="white", metadata={"Description": "Synthetic availability observations and conditional contact headroom"})
    plt.close(figure)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    render(args.source, args.output)

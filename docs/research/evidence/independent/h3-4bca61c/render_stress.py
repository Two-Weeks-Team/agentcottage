"""Plot the checked H3 development stress rows and the separate interval example."""

import argparse
import csv
import statistics
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402


def render(profile, output):
    with profile.open(newline="", encoding="utf-8") as source:
        rows = list(csv.reader(source, delimiter="\t"))
    if len(rows) != 2 or any(len(row) != 5 or row[0] != "H3_RARE_COST" for row in rows):
        raise ValueError("expected the two checked H3 rare-cost stress rows")
    blocks, runs, positives = zip(*[(int(row[1]), int(row[2]), int(row[3])) for row in rows], strict=True)
    if blocks != (12, 60) or runs != (10_000, 10_000):
        raise ValueError("unexpected H3 fixture design")
    p = [100 * positive / count for positive, count in zip(positives, runs, strict=True)]
    plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": "#19304a"})
    figure, (left, right) = plt.subplots(1, 2, figsize=(11.2, 4.8), gridspec_kw={"width_ratios": [1, 1.2]})
    figure.subplots_adjust(left=0.09, right=0.96, bottom=0.26, top=0.73, wspace=0.35)
    figure.text(0.09, 0.91, "H3 synthetic stress  |  Coverage and missing data", fontsize=19, weight="bold")
    figure.text(0.09, 0.84, "Development evidence only. No pilot observations or calibrated method.", fontsize=11)
    bars = left.bar(["12 blocks", "60 blocks"], p, color="#964737", width=0.5)
    left.bar_label(bars, labels=[f"{n:,} / {count:,}" for n, count in zip(positives, runs, strict=True)], padding=4)
    left.set(title="Rare-cost boundary-null simulation", ylabel="False positives (%)", ylim=(0, 105))
    left.axhline(5, color="#264d61", linestyle="--", label="Nominal 5%")
    left.legend(loc="upper right", frameon=False, fontsize=8)

    corners = [[-25] * 12, [-1] * 12, [-25, *([-1] * 11)]]
    upper = [statistics.mean(row) + 1.7959 * statistics.stdev(row) / (len(row) ** 0.5) for row in corners]
    bars = right.bar(["All low", "All high", "Mixed"], upper, color=["#26736d", "#26736d", "#964737"], width=0.5)
    right.bar_label(bars, labels=[f"{value:.2f}" for value in upper], padding=3)
    right.set(title="Provisional upper bound by endpoint choice", ylabel="Scaled cost contrast", ylim=(-30, 5))
    right.axhline(0, color="#264d61", linestyle="--", linewidth=1)
    figure.text(0.09, 0.07, "Left: replayed test counts. Right: conditional arithmetic for 12 intervals [−25, −1] with one-sided t = 1.7959.", fontsize=9)
    figure.savefig(output, dpi=170, facecolor="white", metadata={"Description": "AgentCottage H3 synthetic development stress"})
    plt.close(figure)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    render(args.profile, args.output)

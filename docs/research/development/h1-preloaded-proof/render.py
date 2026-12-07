"""Summarize the paired runs and render the two-loss cost sensitivity."""

import json
from pathlib import Path
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def main():
    source, destination = map(Path, sys.argv[1:])
    rows = [
        json.loads(line)
        for role in (1, 2, 3)
        for line in (source / f"role-{role}" / "profiles.jsonl").read_text().splitlines()
    ]
    conditions = ("available", "absent", "cross_root")
    expected = {
        (role, mask, condition, extra)
        for role in (1, 2, 3)
        for mask in range(16)
        for condition in conditions
        for extra in range(3)
    }
    actual = {
        (row["erased_witness"], row["mask"], row["preload"], row["extra"]) for row in rows
    }
    assert actual == expected and len(rows) == len(expected)
    assert all(
        row["candidate_source_exact"] == row["broadcast_source_exact"] == 12
        and row["broadcast"] == 26
        and row["margin"] == (row["candidate"] <= 18)
        for row in rows
    )
    summaries = []
    for condition in conditions:
        for extra in range(3):
            group = [r for r in rows if r["preload"] == condition and r["extra"] == extra]
            two_losses = [r for r in group if r["mask"].bit_count() == 2]
            summaries.append({
                "preload": condition, "extra": extra,
                "all_passed": sum(r["margin"] for r in group), "all_assigned": len(group),
                "two_loss_passed": sum(r["margin"] for r in two_losses),
                "two_loss_assigned": len(two_losses),
                "two_loss_min": min(r["candidate"] for r in two_losses),
                "two_loss_max": max(r["candidate"] for r in two_losses),
            })
    summary = {"scope": "h1_preloaded_synthetic_development", "profiles": len(rows), "groups": summaries}
    destination.with_suffix(".json").write_text(json.dumps(summary, indent=2) + "\n")

    plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 10})
    figure, axes = plt.subplots(figsize=(8.2, 4.7))
    colors = ("#096B62", "#546B82", "#AD4C37")
    labels = ("Valid preloaded proof", "Proof absent", "Cross-root proof")
    for index, (condition, color, label) in enumerate(zip(conditions, colors, labels, strict=True)):
        for row in summaries:
            if row["preload"] != condition:
                continue
            x = row["extra"] + (index - 1) * 0.18
            low, high = row["two_loss_min"], row["two_loss_max"]
            axes.plot([x, x], [low, high], color=color, linewidth=2.5)
            axes.scatter([x, x], [low, high], color=color, s=38, zorder=3,
                         label=label if row["extra"] == 0 else None)
    axes.axhline(18, color="#243542", linestyle="--", linewidth=1)
    axes.text(2.38, 18.12, "30% gate", ha="right", color="#243542")
    axes.set(xlim=(-0.4, 2.42), ylim=(15.45, 21), xticks=[0, 1, 2], yticks=[16, 17, 18, 19, 20],
             xlabel="Assigned additional contacts", ylabel="Total charged candidate contacts")
    axes.spines[["top", "right"]].set_visible(False)
    axes.grid(axis="y", color="#DEE5EB", linewidth=0.6)
    axes.set_axisbelow(True)
    figure.subplots_adjust(left=0.13, right=0.96, bottom=0.21, top=0.73)
    figure.text(0.13, 0.91, "Two missing first proof attachments", fontsize=17, weight="bold")
    figure.text(0.13, 0.84, "Synthetic paired replay · schedule broadcast used 26 contacts")
    figure.legend(loc="lower center", bbox_to_anchor=(0.54, 0.025), ncols=3, frameon=False)
    figure.savefig(destination, dpi=180)
    plt.close(figure)


if __name__ == "__main__":
    main()

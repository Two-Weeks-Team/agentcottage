"""Render the distinct frozen source and legacy confirmation checks."""

import json
from pathlib import Path
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def render(source, output):
    data = json.loads(source.read_bytes())
    assert data["empirical_primary_credit"] == 0
    assert data["assigned"] == 96 and data["ordered_ablation_pairs"] == 64
    names = ("schedule_broadcast", "unversioned_source", "executor_claim")
    arms = [data["arms"][name] for name in names]
    assert all(arm["schedule_contacts"] == 38 for arm in arms)
    labels = ("Schedule broadcast", "Unversioned source", "Executor claim")
    figure, (sources, claims) = plt.subplots(1, 2, figsize=(8.9, 3.8), gridspec_kw={"width_ratios": [1, 1.1]})
    bars = sources.barh(list(labels), [arm["source_exact"] for arm in arms], height=0.5,
                        color=["#1e576e", "#a24e2f", "#1e576e"])
    sources.bar_label(bars, padding=4, color="#173044", fontsize=9)
    sources.set_xlim(0, 35.5)
    sources.set_xticks([0, 16, 32])
    sources.set_xlabel("Exact source decisions out of 32")
    sources.set_title("Frozen inquiry", loc="left", fontsize=11, fontweight="semibold")
    sources.invert_yaxis()
    sources.spines[["top", "right", "left"]].set_visible(False)
    sources.tick_params(axis="y", length=0)
    sources.grid(axis="x", linewidth=0.6, alpha=0.26)
    sources.set_axisbelow(True)

    claims.axis("off")
    claims.set_title("One modeled claim control", loc="left", fontsize=11, fontweight="semibold")
    distinctions = data["legacy_filtered_vs_raw"]
    table = claims.table(cellText=[
        ["Raw claim", *("Yes" if distinctions["raw"][key] else "No" for key in ("missed", "unsupported"))],
        ["Emitted confirmation", *("Yes" if distinctions["emitted"][key] else "No" for key in ("missed", "unsupported"))],
    ], colLabels=["Evidence field", "Missed", "Unsupported"], colWidths=[0.46, 0.22, 0.32],
       loc="center", cellLoc="left", colLoc="left", bbox=[0.0, 0.38, 1.0, 0.47])
    table.auto_set_font_size(False)
    table.set_fontsize(8.5)
    for (row, _), cell in table.get_celld().items():
        cell.set_edgecolor("#e0e7ed")
        cell.set_facecolor("#eef3f6" if row == 0 else "white")
        if row == 0:
            cell.get_text().set_fontweight("semibold")
    claims.text(0, 0.18, "Both fields give one exact error.", transform=claims.transAxes, fontsize=9, color="#4a5965")
    figure.suptitle("H2 schedule ablations on disclosed fixtures", x=0.035, y=0.96, ha="left", fontsize=14,
                    fontweight="semibold")
    figure.text(0.035, 0.06, "All three arms reach the same 38 schedule contacts. The claim control is a frozen model output.",
                fontsize=9, color="#4a5965")
    figure.subplots_adjust(left=0.18, top=0.79, right=0.97, bottom=0.22, wspace=0.32)
    figure.savefig(output, dpi=160, metadata={"Software": "AgentCottage development evidence"})
    plt.close(figure)


if __name__ == "__main__":
    render(*(Path(arg) for arg in sys.argv[1:]))

"""Render which disclosed synthetic inputs make it to the numerical screen."""

import json
from pathlib import Path
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def render(source, output):
    summary = json.loads(source.read_bytes())
    assert summary["scope"] == "disclosed_synthetic_h3_ordered_draw_provenance"
    complete, incomplete = summary["complete"], summary["incomplete"]
    picks = f"{complete['numerical_only_nominal']} nominal, {complete['numerical_only_adjusted']} adjusted"
    assert summary["empirical_credit"] == 0 and incomplete["selected"] is None
    alternatives = ("same-mask-clone", "swapped-masks")
    assert all(summary["adverse"][case]["aggregate"]["output_sha256"] == complete["output_sha256"]
               and summary["adverse"][case]["ordered_admission"] == "refused" for case in alternatives)
    figure, axis = plt.subplots(figsize=(9, 2.6))
    axis.axis("off")
    table = axis.table(
        cellText=[
            ["Full fixed grid", picks, "Replayed"],
            ["One short and one missing cell", "No selection", "Retained incomplete"],
            ["Duplicate draw with same mask", picks, "Refused before scoring"],
            ["Two exchanged masks", picks, "Refused before scoring"],
        ],
        colLabels=["Synthetic capture", "Histogram-only numerical screen", "Ordered source check"],
        colWidths=[0.32, 0.36, 0.32], cellLoc="left", colLoc="left", bbox=[0.0, 0.04, 1.0, 0.88],
    )
    table.auto_set_font_size(False)
    table.set_fontsize(9.5)
    for (row, column), cell in table.get_celld().items():
        cell.set_edgecolor("#e4e9ef")
        cell.set_facecolor("#edf2f7" if row == 0 else "white")
        if row == 0:
            cell.get_text().set_fontweight("bold")
        if row >= 3 and column == 2:
            cell.get_text().set_color("#9f231c")
            cell.set_facecolor("#fff2f0")
    figure.subplots_adjust(left=0.035, right=0.965, bottom=0.17, top=0.87)
    figure.suptitle("H3 ordered draw check on a fixed synthetic grid", x=0.035, ha="left", fontsize=14,
                    fontweight="semibold")
    figure.text(0.035, 0.07, f"{complete['observed_records']:,} deterministic records across "
                f"{complete['observed_cells']} cells. Numerical selections are fixture outputs.", fontsize=9)
    figure.savefig(output, dpi=160, metadata={"Software": "AgentCottage development evidence"})
    plt.close(figure)


if __name__ == "__main__":
    render(*(Path(arg) for arg in sys.argv[1:]))

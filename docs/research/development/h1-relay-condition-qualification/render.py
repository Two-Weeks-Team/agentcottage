"""Plot observed development results from the retained replay summary."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


summary = json.loads(Path(sys.argv[1]).read_bytes())
assert summary["scope"] == "public_synthetic_development_only"
plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": "#172a3b"})
figure, (admission, costs) = plt.subplots(2, 1, figsize=(11, 5.5), dpi=160)
figure.subplots_adjust(left=0.06, right=0.95, top=0.76, bottom=0.17, hspace=0.45)
figure.text(0.062, 0.93, "H1 proof moved from the second to the third reply", fontsize=19, weight="bold")
figure.text(0.062, 0.86, "Disclosed synthetic replay · 12 roots · Same witness signatures and ordinary receipts", fontsize=11)

admission.axis("off")
admission.set_title("Partial preload · the candidate already closed the affected root", loc="left", fontsize=12, pad=12)
original, late = (summary["partial_preload"][key] for key in ("original", "late"))
composed = summary["composed"]
rows = [
    ["Proof on second reply", original["matrix"]["status"], composed["original"]["disposition"], composed["original"]["paired_comparisons"]],
    ["Proof on third, original source record", late["matrix"]["status"], composed["original-origin"]["disposition"],
     composed["original-origin"]["paired_comparisons"]],
    ["Proof on third, matching source record", late["matrix"]["status"], composed["matched-origin"]["disposition"],
     composed["matched-origin"]["paired_comparisons"]],
]
table = admission.table(cellText=rows,
                        colLabels=["Observed condition", "Sensitivity audit", "Crossed scorer", "Scored comparisons"],
                        cellLoc="left", colLoc="left", colWidths=[0.39, 0.20, 0.19, 0.22], bbox=[0, -0.045, 1, 1.015])
table.auto_set_font_size(False)
table.set_fontsize(9.3)
for (row, col), cell in table.get_celld().items():
    cell.set_edgecolor("#ffffff")
    cell.set_facecolor("#e9eef2" if row in (0, 2) else "#f6f8fa")
    if row == 0:
        cell.set_text_props(weight="bold")
    if row == 3 and col in (2, 3):
        cell.set_facecolor("#fae4d4")
        cell.set_text_props(weight="bold", color="#8a431c")

costs.set_title("Route delivery without preload · candidate charged contacts", loc="left", fontsize=12, pad=9)
costs.set_xlim(16.8, 21.0)
costs.set_ylim(-0.5, 1.5)
costs.set_yticks([0, 1], [])
costs.set_xticks([17, 18, 19, 20, 21])
costs.tick_params(axis="y", length=0)
costs.spines[["top", "left", "right"]].set_visible(False)
costs.spines["bottom"].set_color("#aab8c1")
for position, (tag, label, color) in enumerate((
    ("late", "Third reply", "#915025"), ("original", "Second reply", "#21685e")
)):
    cost = summary["route"][tag]["batch"]["candidate_contacts"]
    costs.text(16.9, position, label, va="center", fontsize=10)
    costs.scatter(cost, position, color=color, s=54, zorder=3)
    costs.text(cost + 0.13, position, str(cost), color=color, va="center", weight="bold")
costs.axvline(18, color="#83919a", linestyle="--", linewidth=1.0)
costs.text(18.06, 1.43, "18-contact cap", fontsize=9, color="#586572")
figure.text(0.062, 0.055, "Both route scenarios keep 12/12 sources. Broadcast costs 26. Empirical primary credit is zero.",
            fontsize=10, color="#40566f")
figure.savefig(sys.argv[2], metadata={"Software": "AgentCottage H1 development replay renderer"})

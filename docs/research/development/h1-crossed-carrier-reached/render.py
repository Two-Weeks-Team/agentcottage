"""Render the fixed reached-only development comparisons."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


data = json.loads(Path(sys.argv[1]).read_bytes())
assert data["scope"] == "disclosed_synthetic_reached_carrier_controls" and data["empirical_primary_credit"] == 0
ordered = [
    ("reached", "Assigned route delivery"),
    ("preload-mode-mismatch", "Mismatched preload mode"),
    ("legacy-duplicate", "Duplicate on third reply · legacy scorer"),
    ("duplicate", "Duplicate on third reply · condition-qualified scorer"),
]
rows = []
for name, label in ordered:
    score = data["cases"][name]
    assert score["observed_physical"] == 94 and score["h2_assigned"] == 48
    rows.append([label, score["candidate_charged"], score["broadcast_charged"], score["comparisons"]])

plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": "#203346"})
fig, ax = plt.subplots(figsize=(10.6, 3.6), dpi=160)
fig.subplots_adjust(left=0.06, right=0.95, top=0.66, bottom=0.22)
fig.text(0.06, 0.88, "Carrier-condition checks when the candidate starts without proof",
         fontsize=17.5, weight="bold")
fig.text(0.06, 0.77, "Disclosed synthetic workload · 12 roots · four proofs reached in ordinary replies", fontsize=10.5)
ax.axis("off")
grid = ax.table(cellText=rows, colLabels=["Control", "Candidate\ncharges", "Broadcast\ncharges", "H1 paired\ncomparisons"],
                cellLoc="left", colLoc="left", colWidths=[0.58, 0.13, 0.13, 0.16], bbox=[0, 0, 1, 1])
grid.auto_set_font_size(False)
grid.set_fontsize(9.7)
for (row, column), cell in grid.get_celld().items():
    cell.set_edgecolor("white")
    cell.set_facecolor("#e6edf1" if row % 2 == 0 else "#f4f7f9")
    if row == 0:
        cell.set_text_props(weight="bold")
    if column == 3 and row in (2, 4):
        cell.set_facecolor("#dcece7")
        cell.set_text_props(color="#205c4e", weight="bold")
fig.text(0.06, 0.11, "One preparation charge is included. All controls preserve 94 physical attempts and 48 H2 assignments.",
         fontsize=9.5, color="#40596f")
fig.text(0.06, 0.055, "The duplicate reaches broadcast only. Empirical primary credit is zero.", fontsize=9.5, color="#40596f")
fig.savefig(sys.argv[2], metadata={"Software": "AgentCottage H1 reached carrier development renderer"})

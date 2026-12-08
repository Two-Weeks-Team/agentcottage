"""Render the disclosed frozen schedule qualification controls."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


summary = json.loads(Path(sys.argv[1]).read_bytes())
assert summary["scope"] == "synthetic_frozen_schedule_carrier_qualification"
assert summary["empirical_primary_credit"] == 0
tests = (
    ("admitted", "Signed R2.1 process, assigned carrier"),
    ("late-duplicate", "Duplicate proof on the third reply"),
    ("frozen-input-mismatch", "Changed frozen child input"),
    ("modern-substitution", "Modern process in the schedule role"),
)
rows = []
for name, text in tests:
    case = summary["cases"][name]
    rows.append([text, case["physical"], case.get("comparisons", "Withheld before grading"),
                 case.get("h2_assigned", "Withheld")])

plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": "#203346"})
fig, ax = plt.subplots(figsize=(10.7, 3.6), dpi=160)
fig.subplots_adjust(left=0.06, right=0.95, top=0.66, bottom=0.22)
fig.text(0.06, 0.87, "H1 carrier qualification with the signed R2.1 schedule policy",
         fontsize=17, weight="bold")
fig.text(0.06, 0.76, "Disclosed synthetic workload · 12 roots · assigned control costs 18 versus 26",
         fontsize=10.5)
ax.axis("off")
grid = ax.table(cellText=rows, colLabels=["Control", "Physical\nrequests", "H1 paired comparisons", "H2 assignments"],
                cellLoc="left", colLoc="left", colWidths=[0.45, 0.13, 0.25, 0.17], bbox=[0, 0, 1, 1])
grid.auto_set_font_size(False)
grid.set_fontsize(9.6)
for (row, column), cell in grid.get_celld().items():
    cell.set_edgecolor("white")
    cell.set_facecolor("#e6edf1" if row % 2 == 0 else "#f4f7f9")
    if row == 0:
        cell.set_text_props(weight="bold")
    if column == 2 and row > 0:
        cell.set_facecolor("#dcece7")
        cell.set_text_props(color="#205c4e", weight="bold")
fig.text(0.06, 0.11, "The frozen child receives ordinary receipts. The carrier check uses the same broker observations.",
         fontsize=9.6, color="#40596f")
fig.text(0.06, 0.055, "The overall study is inconclusive. Empirical primary credit is zero.",
         fontsize=9.6, color="#40596f")
fig.savefig(sys.argv[2], metadata={"Software": "AgentCottage frozen schedule development renderer"})

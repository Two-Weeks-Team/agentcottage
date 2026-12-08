"""Render the fixed synthetic complete-registry comparison."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


data = json.loads(Path(sys.argv[1]).read_bytes())
assert data["scope"] == "disclosed_synthetic_complete_registry_frozen_selective"
assert data["empirical_primary_credit"] == 0
canonical, variant = (data[label] for label in ("canonical", "whitespace"))
assert canonical["charges"] == variant["charges"]
assert canonical["physical"] == variant["physical"] == 86
assert canonical["h2_assigned"] == variant["h2_assigned"] == 48
arms = ("schedule_broadcast", "candidate", "frozen_r21", "independent_comparator")
labels = ("Frozen schedule", "Candidate, including preparation", "Frozen selective", "Modeled fourth arm")
colors = ("#718996", "#256e77", "#ad6838", "#a6aeb3")

plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": "#203346"})
fig, axes = plt.subplots(1, 2, figsize=(10.8, 4.2), dpi=160, gridspec_kw={"width_ratios": [1.18, 1]})
fig.subplots_adjust(left=0.25, right=0.95, top=0.66, bottom=0.25, wspace=0.46)
fig.text(0.06, 0.89, "Complete-registry comparison with both frozen R2.1 policies",
         fontsize=17, weight="bold")
fig.text(0.06, 0.78, "One disclosed synthetic workload · 12/12 exact sources in every arm", fontsize=10.5)
cost, compare = axes
for row, (arm, color) in enumerate(zip(arms, colors, strict=True)):
    charges = canonical["charges"][arm]
    cost.barh(row, charges, height=0.54, color=color)
    cost.text(charges + 0.5, row, str(charges), va="center", fontsize=10)
cost.set_yticks(range(len(labels)), labels)
cost.tick_params(axis="y", length=0, pad=6, labelsize=9)
cost.set_xlim(0, 32)
cost.set_xticks([0, 8, 16, 24, 32])
cost.invert_yaxis()
cost.set_xlabel("Charged requests")
cost.spines[["top", "right", "left"]].set_visible(False)

compare.axis("off")
grid = compare.table(
    cellText=[("Exact claim", canonical["comparisons"]), ("One added space", variant["comparisons"])],
    colLabels=["Signed claim", "H1 pairs"],
    cellLoc="left", colLoc="left", colWidths=[0.55, 0.45], bbox=[0, 0.27, 1, 0.64],
)
grid.auto_set_font_size(False)
grid.set_fontsize(9.5)
for (row, column), cell in grid.get_celld().items():
    cell.set_edgecolor("white")
    cell.set_facecolor("#e6edf1" if row % 2 == 0 else "#f4f7f9")
    if row == 0:
        cell.set_text_props(weight="bold")
    if row == 2 and column == 1:
        cell.set_facecolor("#dcece7")
        cell.set_text_props(weight="bold")
fig.text(0.06, 0.105, "Both controls retain 86 charged requests and 48 H2 assignments. The frozen child sees the same normalized claim.",
         fontsize=9.6, color="#40596f")
fig.text(0.06, 0.06, "The original missing replies stay missing. Empirical primary credit is zero.",
         fontsize=9.6, color="#40596f")
fig.savefig(sys.argv[2], metadata={"Software": "AgentCottage frozen selective development renderer"})

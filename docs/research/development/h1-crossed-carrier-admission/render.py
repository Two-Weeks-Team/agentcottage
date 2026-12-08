"""Compare retained legacy and condition-qualified H1 results for the fixed fixture."""

import json
from pathlib import Path
import sys
import tarfile

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


summary_path, archive_path, output = (Path(arg) for arg in sys.argv[1:])
summary = json.loads(summary_path.read_bytes())
assert summary["scope"] == "development_only" and summary["empirical_primary_credit"] == 0
cases = ("original", "original-origin", "matched-origin")
descriptions = ("Second reply, assigned carrier", "Third reply, original source record",
                "Third reply, matching source record")
with tarfile.open(archive_path, "r:gz") as archive:
    table = []
    for label, case in zip(descriptions, cases, strict=True):
        data = json.load(archive.extractfile(f"legacy-{case}/stdout.json"))
        prior, = [row for row in data["report"]["cells"] if row["arms"]]
        new = summary["profiles"][case]
        table.append([label, len(prior["compared"]), new["comparisons"]])
        assert data["coverage"]["confirmed_attempts"] == new["physical_attempts"] == 91
        assert data["joint"]["assigned"] == new["h2_assignments"] == 48

plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": "#203346"})
fig, ax = plt.subplots(figsize=(10.4, 3.45), dpi=160)
fig.subplots_adjust(left=0.065, right=0.945, top=0.62, bottom=0.24)
fig.text(0.065, 0.86, "H1 comparisons after carrier-condition verification", fontsize=18, weight="bold")
fig.text(0.065, 0.75, "Disclosed synthetic replay · fixed 12-root workload · counts are paired comparisons", fontsize=10.5)
ax.axis("off")
grid = ax.table(cellText=table, colLabels=["Case", "Original scorer", "Condition-qualified scorer"],
                cellLoc="left", colLoc="left", colWidths=[0.47, 0.22, 0.31], bbox=[0, 0, 1, 1])
grid.auto_set_font_size(False)
grid.set_fontsize(10.5)
for (row, column), cell in grid.get_celld().items():
    cell.set_edgecolor("white")
    cell.set_facecolor("#e6edf1" if row % 2 == 0 else "#f4f7f9")
    if row == 0:
        cell.set_text_props(weight="bold")
    if row == 3 and column == 2:
        cell.set_facecolor("#d5eee6")
        cell.set_text_props(color="#185b4b", weight="bold")
fig.text(0.065, 0.12, "Each case retains 91 charged requests across all arms and 48 H2 assignments.",
         fontsize=10, color="#40596f")
fig.text(0.065, 0.06, "The study remains inconclusive. Empirical primary credit is zero.", fontsize=10, color="#40596f")
fig.savefig(output, metadata={"Software": "AgentCottage H1 crossed-carrier development renderer"})

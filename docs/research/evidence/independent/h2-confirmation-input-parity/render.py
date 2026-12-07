import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
from matplotlib import pyplot as plt


source, output = map(Path, sys.argv[1:])
results = json.loads(source.read_text())
assert results["primary_study_results"] == 0
labels = {
    "asymmetric_published": "Original asymmetric claims",
    "shared_wrong_claim": "Shared wrong claim",
    "shared_correct_claim": "Shared correct claim",
    "shared_wrong_claim_one_missing_runtime": "Shared wrong claim\nExecutor runtime read-back missing",
}

fig = plt.figure(figsize=(10.6, 4.6), facecolor="#ffffff")
ax = fig.add_axes((0.045, 0.16, 0.91, 0.57))
ax.set_axis_off()
ax.set(xlim=(0, 1), ylim=(-0.15, 4.4))
fig.text(0.045, 0.91, "H2 confirmation under matched and unmatched inputs", fontsize=19, weight="bold", color="#192733")
fig.text(0.045, 0.83, "Synthetic development fixtures · four replays, 192 assignments each", fontsize=11, color="#445762")

positions = (0.018, 0.53, 0.73, 0.91)
ax.text(positions[0], 4, "Fault input at ordinary-0", weight="bold", fontsize=10)
for x, header in zip(positions[1:], ("Schedule record", "Executor record", "Cross-arm gate"), strict=True):
    ax.text(x, 4, header, weight="bold", fontsize=10, ha="center")

for index, case in enumerate(results["cases"]):
    y = 3.32 - 1.02 * index
    ax.axhspan(y - 0.45, y + 0.45, color="#f1f5f7" if index % 2 == 0 else "#fafbfc", linewidth=0)
    ax.text(positions[0], y, labels[case["case"]], fontsize=10, va="center")
    for x, key in zip(positions[1:3], ("schedule_record_errors", "executor_record_errors"), strict=True):
        counts = case[key]
        ax.text(x, y, f"{counts['independent']} / {counts['executor']}", ha="center", va="center", fontsize=12)
    outcome = case["current_gates"]["independent_confirmation"]
    ax.text(positions[3], y, outcome.capitalize(), ha="center", va="center", fontsize=10,
            color={"passed": "#20564f", "failed": "#902d25"}[outcome], weight="bold")

fig.text(0.045, 0.064, "Record counts show independent / executor confirmation errors on the same audited write.",
         fontsize=10, color="#445762")
fig.savefig(output, dpi=170, metadata={"Description": "Development-only H2 fixture sensitivity. No primary study runs."})

"""Render the fixed H1 development sweep from actual test rows."""
import csv
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

if matplotlib.__version__ != "3.10.8":
    raise SystemExit("Matplotlib 3.10.8 is required for the recorded image")

profile, output = map(Path, sys.argv[1:])
with profile.open(newline="", encoding="utf-8") as stream:
    rows = list(csv.reader(stream, delimiter="\t"))

grouped = {}
for kind, mask, cost, comparator, passed in rows:
    assert kind == "H1_MASK" and comparator == "26"
    grouped.setdefault(mask.count("1"), set()).add((int(cost), passed))
assert len(rows) == 16 and set(grouped) == set(range(5))
assert all(len(values) == 1 for values in grouped.values())
points = [next(iter(grouped[missing])) for missing in range(5)]
costs = [cost for cost, _ in points]
colors = ["#24695f" if passed == "true" else "#a14437" for _, passed in points]

fig, axis = plt.subplots(figsize=(8.4, 4.5), dpi=140)
fig.patch.set_facecolor("#fbfaf6")
axis.set_facecolor("#fbfaf6")
axis.bar(range(5), costs, color=colors, width=0.59)
axis.axhline(26, linestyle="--", color="#586c7b", linewidth=1.3, label="Broadcast benchmark: 26")
axis.axhline(18, linestyle=":", color="#1d2d40", linewidth=1.6, label="30% gate: at most 18")
for index, cost in enumerate(costs):
    axis.text(index, cost - 1.4, f"{cost}\n{100 * (26 - cost) / 26:.1f}% saved",
              ha="center", va="top", color="white", weight="bold", fontsize=9)
axis.set_ylim(0, 32)
axis.set_xticks(range(5))
axis.set_xlabel("Closure roots missing their first proof reply")
axis.set_ylabel("Charged addressed contacts")
axis.legend(loc="upper right", frameon=False, fontsize=8, ncols=2)
axis.spines[["top", "right"]].set_visible(False)
axis.set_title("Fallback preserves 12 of 12 source decisions in every mask",
               loc="left", pad=12, fontsize=13, weight="bold")
fig.text(0.12, 0.035, "Synthetic only. Backup reply available. Zero separate proof-acquisition calls.",
         fontsize=8.5, color="#34465a")
fig.subplots_adjust(left=0.12, right=0.98, top=0.87, bottom=0.19)
fig.savefig(output, metadata={"Software": "AgentCottage resilient H1 development v1"})

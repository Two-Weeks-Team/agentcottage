import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Patch


source, image = map(Path, sys.argv[1:])
summary = json.loads(source.read_bytes())
profiles = [row for row in summary["profiles"] if row["missing_registry_outcome"] == "timeout"]
assert len(profiles) == 16 and [row["mask"] for row in profiles] == list(range(16))
assert {row["schedule_broadcast"] for row in profiles} == {26}
assert {row["source_exact_per_arm"] for row in profiles} == {12}

complete, intermittent, unavailable, other = "#176b70", "#c27626", "#623a60", "#879caf"
balanced_masks = {5, 6, 9, 10}


def color(mask):
    if mask == 0:
        return complete
    if mask in balanced_masks:
        return intermittent
    if mask == 15:
        return unavailable
    return other


fig, ax = plt.subplots(figsize=(10.3, 4.7), layout="constrained")
masks = [row["mask"] for row in profiles]
counts = [row["frozen_r21"] for row in profiles]
bars = ax.bar(masks, counts, color=[color(mask) for mask in masks], width=0.72, zorder=3)
ax.bar_label(bars, padding=3, fontsize=9)
ax.axhline(26, color="#20394d", linewidth=1.4, zorder=4)
ax.axhline(18, color="#20394d", linewidth=1, linestyle="--", zorder=4)
label_background = {"facecolor": "white", "edgecolor": "none", "pad": 1.8}
ax.text(15.6, 26, "Broadcast 26", va="center", fontsize=9, bbox=label_background, zorder=5)
ax.text(15.6, 18, "30% cap 18", va="center", fontsize=9, bbox=label_background, zorder=5)
ax.set(xlabel="Registry timeout mask (bit 0 and 1 cover 3 routes each, bit 2 and 3 cover 4 each)",
       ylabel="Charged contacts per 12-root profile", xticks=masks, ylim=(0, 34), xlim=(-0.6, 17.6))
ax.set_xticklabels([f"{mask:04b}" for mask in masks], fontsize=8)
ax.set_title("Frozen R2.1 uses 16 to 30 contacts as registry replies disappear", loc="left", weight="bold", pad=20)
ax.text(0, 1.02, "Disclosed synthetic workload · 12/12 exact source decisions in both arms in every profile",
        transform=ax.transAxes, fontsize=9, color="#34485c")
ax.legend(handles=[Patch(color=complete, label="Complete"),
                   Patch(color=intermittent, label="Balanced intermittent"),
                   Patch(color=unavailable, label="Unavailable"),
                   Patch(color=other, label="Other sensitivity patterns")],
          loc="upper center", bbox_to_anchor=(0.5, -0.18), ncols=4, frameon=False, fontsize=9)
ax.spines[["top", "right"]].set_visible(False)
ax.grid(axis="y", color="#e5eaee", linewidth=0.7, zorder=0)
fig.savefig(image, dpi=150, facecolor="white")

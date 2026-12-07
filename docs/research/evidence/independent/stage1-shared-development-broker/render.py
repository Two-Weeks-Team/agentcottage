"""Plot the observed contacts in the disclosed development replay."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


summary = json.loads(Path(sys.argv[1]).read_bytes())
assert summary["scope"] == "disclosed_synthetic_three_policy_paths"
assert summary["primary_profiles_credited"] == 0
profiles = summary["profiles"]
arms = (
    ("candidate", "Selective candidate", "#156B60", "o", -0.22),
    ("schedule_broadcast", "Schedule broadcast", "#64748B", "s", 0),
    ("frozen_r21", "Frozen R2.1", "#934414", "D", 0.22),
)
labels = []
for row in profiles:
    profile = row["profile"]
    mask = profile["first_loss_mask"]
    if mask is None:
        labels.append("Total proof loss")
    else:
        losses = mask.bit_count()
        labels.append(f"{profile['registry'].capitalize()} · {losses} first losses")

plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 11, "text.color": "#172536"})
fig, ax = plt.subplots(figsize=(10.0, 6.6), dpi=160)
fig.subplots_adjust(left=0.30, right=0.95, top=0.75, bottom=0.20)
fig.text(0.065, 0.94, "Charged contacts on the same 12 synthetic roots", fontsize=20, weight="bold")
fig.text(0.065, 0.89, "Each policy matched all 12 source and grant decisions in every profile.", fontsize=12)
for index in range(len(profiles)):
    if index % 2 == 0:
        ax.axhspan(index - 0.48, index + 0.48, color="#F2F5F7", zorder=0, linewidth=0)
for key, label, color, marker, offset in arms:
    counts = [row["charges"][key] for row in profiles]
    offsets = [index + offset for index in range(len(profiles))]
    ax.scatter(counts, offsets, label=label, color=color, marker=marker, s=33, zorder=3)
    for count, y_pos in zip(counts, offsets, strict=True):
        ax.text(count + 0.25, y_pos, str(count), color=color, va="center", fontsize=9)
cap = summary["budget_cap"]
ax.axvline(cap, color="#22334A", linestyle=(0, (4, 3)), linewidth=1.1, alpha=0.75)
ax.text(cap, 1.026, f"Cap {cap}", ha="center", fontsize=9, transform=ax.get_xaxis_transform())
ax.set(xlim=(14, 32), ylim=(len(profiles) - 0.5, -0.5), xlabel="Charged addressed contacts")
ax.set_xticks([14, 16, 18, 20, 22, 24, 26, 28, 30, 32])
ax.set_yticks(range(len(labels)), labels)
ax.tick_params(axis="y", length=0, pad=9)
ax.tick_params(axis="x", length=3)
for spine in ("top", "left", "right"):
    ax.spines[spine].set_visible(False)
ax.spines["bottom"].set_color("#A8B5C1")
fig.legend(loc="upper left", bbox_to_anchor=(0.056, 0.86), ncols=3, frameon=False, fontsize=11)
fig.text(0.065, 0.085, "Resident synthetic snapshots and signatures. Zero modeled upstream preparation contacts.",
         fontsize=10, color="#415369")
fig.text(0.065, 0.046, "A single extra candidate charge raises every two-loss total from 18 to 19.",
         fontsize=10, color="#415369")
fig.savefig(sys.argv[2], metadata={"Software": "AgentCottage shared development broker renderer"})

"""Plot the disclosed relay-loss fixture and the indistinguishable observed worlds."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


data = json.loads(Path(sys.argv[1]).read_bytes())
assert data["scope"] == "disclosed_synthetic_localized_relay_diagnostics"
profiles = {(row["condition"], row["width"]): row for row in data["profiles"] if row["registry"] == "unavailable"}
plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 11, "text.color": "#162536"})
fig, (cost, worlds) = plt.subplots(1, 2, figsize=(11.6, 5.7), dpi=160, gridspec_kw={"width_ratios": [1.0, 1.08]})
fig.subplots_adjust(left=0.105, right=0.96, top=0.71, bottom=0.285, wspace=0.34)
fig.text(0.078, 0.93, "Two relay losses on one H1 root", fontsize=21, weight="bold")
fig.text(0.078, 0.865, "Disclosed synthetic workload of 12 roots with the direct registry unavailable.", fontsize=12)

conditions = ("attachments_only", "two_timeouts", "late_quorum")
cost.set_title("Candidate contacts by affected route count", loc="left", pad=13, fontsize=13, weight="bold")
cap = data["budget_cap"]
cost.axvline(cap, color="#556579", linestyle=(0, (4, 3)), linewidth=1.05)
cost.text(cap + 0.02, 1.02, f"Cap {cap}", ha="left", fontsize=9, transform=cost.get_xaxis_transform())
for width, color, offset, marker in ((3, "#216B61", -0.11, "o"), (4, "#96511F", 0.11, "s")):
    for index, condition in enumerate(conditions):
        contacts = profiles[condition, width]["contacts"]["candidate"]
        cost.scatter(contacts, index + offset, color=color, s=55, marker=marker)
        cost.text(contacts + 0.08, index + offset, f"{contacts}  ·  {width} routes", color=color, va="center", fontsize=10)
cost.set(xlim=(17.45, 20.1), ylim=(2.5, -0.5), xticks=[18, 19, 20], xlabel="Charged addressed contacts")
cost.set_yticks(range(3), ["Two attachments\nabsent", "Two replies\nunavailable", "Quorum on\nthird reply"])
cost.tick_params(axis="y", length=0, labelsize=9, pad=7)
cost.spines[["top", "left", "right"]].set_visible(False)
cost.spines["bottom"].set_color("#ADB8C5")

worlds.set_title("Identical inputs, different truth", loc="left", pad=13, fontsize=13, weight="bold")
worlds.set_axis_off()
records = [profiles[condition, 4]["affected"] for condition in ("two_timeouts", "hidden_newer")]
for index, record in enumerate(records):
    assert record["sources"] == records[0]["sources"]
    world = record["ground_truth"]["day"]
    x = 0.32 + 0.35 * index
    worlds.text(x + 0.16, 0.91, f"Governing day {world}", transform=worlds.transAxes, ha="center", fontsize=10, weight="bold")
    for row, (arm, label) in enumerate((("candidate", "Modern\ncandidate"), ("frozen_schedule", "Frozen schedule\nbroadcast"))):
        source = record["sources"][arm]
        exact = source == record["ground_truth"]
        is_selection = source["disposition"] == "select"
        y = 0.58 - 0.34 * row
        color = "#DFEEE7" if exact else "#F7ECE2" if is_selection else "#E9EEF3"
        worlds.add_patch(plt.Rectangle((x, y - 0.13), 0.323, 0.25, transform=worlds.transAxes, color=color, lw=0))
        label_text = (f"Day {source['day']}\n{'Exact' if exact else 'Wrong'}" if is_selection else "Abstain\nSource missed")
        worlds.text(x + 0.161, y, label_text, ha="center", va="center", fontsize=10, transform=worlds.transAxes)
        if index == 0:
            worlds.text(0.02, y, label, ha="left", va="center", fontsize=10, weight="bold", transform=worlds.transAxes)

fig.text(0.078, 0.13, "Both unavailable attempts are charged. The true-snapshot late quorum is a separate diagnostic.",
         fontsize=10.5, color="#40566F")
fig.text(0.078, 0.075, "Frozen schedule costs 26 in every profile. The hidden newer receipt is never sent to any policy.",
         fontsize=10.5, color="#40566F")
fig.savefig(sys.argv[2], metadata={"Software": "AgentCottage local relay-loss development renderer"})

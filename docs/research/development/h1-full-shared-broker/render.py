"""Plot the actual contact totals of the disclosed three-path cross."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


data = json.loads(Path(sys.argv[1]).read_bytes())
assert data["scope"] == "disclosed_synthetic_full_broker_cross" and data["primary_profiles_credited"] == 0
plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 11, "text.color": "#162536"})
fig, (candidate, baselines) = plt.subplots(1, 2, figsize=(11.5, 6.4), dpi=160)
fig.subplots_adjust(left=0.075, right=0.965, top=0.72, bottom=0.29, wspace=0.38)
fig.text(0.075, 0.93, "The same broker, 144 disclosed H1 profiles", fontsize=21, fontweight="bold")
fig.text(0.075, 0.875, "All three comparison paths matched the 12-root source and grant oracle in every profile.", fontsize=12)
fig.text(0.075, 0.83, "Resident synthetic evidence. Zero additional issuance or refresh contacts counted in this replay.",
         fontsize=11, color="#42566B")

grouped = {losses: [cell["charges"]["candidate"] for cell in data["cells"] if cell["first_loss_mask"].bit_count() == losses]
           for losses in range(5)}
counts = [len(values) for values in grouped.values()]
contacts = [values[0] for values in grouped.values()]
assert all(len(set(values)) == 1 for values in grouped.values())
cap = data["budget_cap"]
candidate.set_title("Candidate by first-attachment losses", loc="left", pad=14, fontsize=13, fontweight="bold")
candidate.axhspan(cap, 21.2, color="#F9EEE8", zorder=0)
candidate.axhline(cap, color="#526274", linestyle=(0, (4, 3)), linewidth=1.0)
candidate.plot(range(5), contacts, color="#2C766C", linewidth=1.6, alpha=0.8)
for losses, count, cost in zip(range(5), counts, contacts, strict=True):
    color = "#236C60" if cost <= cap else "#993F20"
    candidate.scatter(losses, cost, color=color, s=56, zorder=3)
    candidate.text(losses, cost + 0.30, str(cost), ha="center", color=color, fontweight="bold")
candidate.set(xticks=range(5), xticklabels=[f"{n}\n{count} profiles" for n, count in zip(range(5), counts, strict=True)],
              ylim=(15.35, 21.05), yticks=range(16, 21), xlabel="Missing first attachments", ylabel="Addressed contacts")
candidate.set_xlim(-0.46, 4.46)
candidate.text(4.41, cap - 0.22, "Cap 18", ha="right", va="top", fontsize=9, color="#526274")

registry = ["complete", "intermittent", "unavailable"]
historical = [data["frozen_selective_by_registry"][state] for state in registry]
broadcast = data["frozen_schedule_contacts_per_profile"]
baselines.set_title("Frozen R2.1 by registry availability", loc="left", pad=14, fontsize=13, fontweight="bold")
baselines.axhline(cap, color="#526274", linestyle=(0, (4, 3)), linewidth=1.0)
baselines.plot(range(3), historical, color="#934414", linewidth=1.7, marker="D", label="Frozen selective")
baselines.plot(range(3), [broadcast] * 3, color="#456789", linewidth=1.7, marker="s", label="Frozen schedule broadcast")
for x, y in enumerate(historical):
    baselines.text(x, y + (-1.45 if y == 23 else 0.85), str(y), color="#934414", ha="center", fontweight="bold")
baselines.text(1, broadcast + 0.85, str(broadcast), color="#456789", ha="center", fontweight="bold")
baselines.set(xticks=range(3), xticklabels=[name.capitalize() for name in registry], ylim=(14, 33),
              yticks=[16, 18, 22, 26, 30], ylabel="Addressed contacts")
baselines.set_xlim(-0.32, 2.32)
baselines.legend(loc="lower right", frameon=False, fontsize=9)
for ax in (candidate, baselines):
    ax.spines[["top", "right"]].set_visible(False)
    ax.spines[["bottom", "left"]].set_color("#AAB6C2")

passes = data["candidate_passes_by_hypothetical_additional_charge"]
fig.text(0.075, 0.155, "Total proof loss control", fontsize=11, fontweight="bold")
fig.text(0.075, 0.115, "Candidate 26 · Frozen schedule 26 · Frozen selective 30", fontsize=10, color="#42566B")
fig.text(0.548, 0.155, "Hypothetical extra candidate charges", fontsize=11, fontweight="bold")
fig.text(0.548, 0.115, f"0, 1 and 2 extra contacts leave {passes['0']}, {passes['1']} and {passes['2']} profiles at or below 18.",
         fontsize=10, color="#42566B")
fig.savefig(sys.argv[2], metadata={"Software": "AgentCottage full shared broker development renderer"})

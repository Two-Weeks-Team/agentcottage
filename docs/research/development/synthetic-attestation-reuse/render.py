"""Render the assigned-window development cost profile from the captured trace."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


trace = json.loads(Path(sys.argv[1]).read_bytes())
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
keep = ("tick", "candidate_contacts", "broadcast_contacts", "budget", "qualified_uses", "reason")
profile = {name: [{key: window[key] for key in keep} for window in run["windows"]]
           for name, run in trace["scenarios"].items()}
(out / "profile.json").write_text(json.dumps(profile, indent=2, sort_keys=True) + "\n")

fig, (series, exceptions) = plt.subplots(1, 2, figsize=(11, 4.8), layout="constrained")
limit = trace["budget_limit"]
for key, color, marker in [("always_acquire", "#864AA9", "o"), ("stable_reuse", "#177A77", "o"),
                           ("expiry", "#A33429", "x"), ("renewal", "#235BA7", "+")]:
    rows = profile[key]
    series.plot([row["tick"] for row in rows], [row["candidate_contacts"] for row in rows],
                label=key.replace("_", " ").capitalize(), color=color, marker=marker, markersize=8)
series.axhline(limit, color="#57606A", linestyle="--", linewidth=1, label="Budget cap")
series.set(xticks=[10, 11, 12, 13], ylim=(11, 32), xlabel="Assigned window tick",
           ylabel="Charged addressed contacts", title="Four-window sequences")
series.legend(loc="upper left", frameon=False, fontsize=8, ncols=2)
failed = [(name, row["candidate_contacts"]) for name, rows in profile.items()
          for row in rows if row["budget"] == "fail"]
labels = [name.replace("_", " ") for name, _ in failed]
positions = range(len(labels))
exceptions.barh(positions, [cost for _, cost in failed], color="#A33429", height=0.61)
exceptions.axvline(limit, color="#57606A", linestyle="--", linewidth=1)
exceptions.set(yticks=list(positions), yticklabels=labels, xlim=(0, 34),
               xlabel="Charged addressed contacts", title="All windows that missed the cap")
exceptions.tick_params(axis="y", labelsize=8)
exceptions.invert_yaxis()
for i, (_, value) in enumerate(failed):
    exceptions.text(value + 0.4, i, str(value), va="center", fontsize=8)
fig.suptitle("Reusable attestations on the fixed H1 synthetic mix", fontweight="bold", fontsize=14)
fig.text(0.5, 0.008, "Development fixtures only · 26-contact schedule comparator · 18-contact budget cap",
         ha="center", fontsize=8, color="#3C4553")
fig.get_layout_engine().set(rect=(0, 0.04, 1, 0.95))
fig.savefig(out / "AgentCottage-H1-Attestation-Reuse.png", dpi=150)

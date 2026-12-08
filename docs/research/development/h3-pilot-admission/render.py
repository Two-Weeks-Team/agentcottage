"""Show modeled eligibility decisions with planned case denominators retained."""

import argparse
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")

import matplotlib.pyplot as plt


def render(first, binding, output):
    cases = json.loads(first.read_bytes())["cases"]
    cases.update(json.loads(binding.read_bytes())["cases"])
    rows = (
        ("complete_synthetic_scope", "All modeled enrollment and scope records present"),
        ("missing_one_operator_consent", "One consent row absent"),
        ("different_alias_same_subject", "Two operator aliases share a subject"),
        ("evaluator_aliases_coordinator", "Evaluator and coordinator share a subject"),
        ("scope_budget_below_frozen_bounds", "Authorized budget below frozen allocations"),
        ("withheld_scope_preserves_separately_bound_withdrawal", "Unverified linkage with a separately known withdrawal"),
        ("withdrawal_disposition_omitted", "Withdrawal status is unrecorded"),
    )
    plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 11})
    fig, ax = plt.subplots(figsize=(11.5, 4.6), dpi=170)
    fig.subplots_adjust(left=0.075, right=0.95, top=0.76, bottom=0.18)
    fig.suptitle("H3 pilot eligibility checks retain all planned cases",
                 x=0.075, y=0.94, ha="left", fontsize=17, fontweight="bold")
    fig.text(0.075, 0.85, "Disclosed synthetic assignment · six matched triples and 18 episodes", color="#405263")
    ax.set_xlim(0, 1)
    ax.set_ylim(7.1, -0.8)
    ax.axis("off")
    ax.text(0, -0.45, "Synthetic authority and consent case", weight="bold")
    ax.text(0.63, -0.45, "Preflight", weight="bold")
    ax.text(0.85, -0.45, "Assigned slots", weight="bold")
    for index, (case, label) in enumerate(rows):
        result = cases[case]
        good = result["admission"] == "qualified_fixture"
        ax.axhline(index + 0.46, color="#d5dee6", lw=0.7)
        ax.text(0, index, label, va="center")
        ax.text(0.63, index, "Qualified fixture" if good else "Withheld", va="center",
                color="#285c82" if good else "#984429")
        ax.text(0.85, index, str(result["slots"]), va="center", color="#405263")
    fig.text(0.075, 0.07, "This rehearsal recorded zero real pilot authorizations, starts or observed episodes.",
             color="#405263", fontsize=10)
    fig.savefig(output, metadata={"Software": "AgentCottage development evidence"})
    plt.close(fig)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("binding", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    render(args.first, args.binding, args.output)

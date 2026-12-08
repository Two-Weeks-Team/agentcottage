"""Draw a scoped comparison of submitted-only and eligible savings."""

import argparse
from fractions import Fraction
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")

import matplotlib.pyplot as plt


def percent(value):
    return float(100 * Fraction(value))


def render(first_path, inventory_path, output):
    cases = json.loads(first_path.read_bytes())["cases"]
    cases.update(json.loads(inventory_path.read_bytes())["cases"])
    rows = (
        ("eight_closed", "Verified · 8 prep contacts"),
        ("ten_closed", "Verified · 10 prep contacts"),
        ("same_endpoint_retry", "Verified · same endpoint retry"),
        ("omitted_two", "Withheld · submission omits two"),
        ("scope_swap_same_totals", "Withheld · same totals, different allocation"),
        ("overlap", "Withheld · charge appears in both views"),
        ("both_omit_charged", "Withheld · both views omit two"),
    )
    plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 11})
    fig, ax = plt.subplots(figsize=(10.4, 5.2), dpi=170)
    fig.subplots_adjust(left=0.43, right=0.94, top=0.79, bottom=0.21)
    fig.suptitle("Matching cost totals can conceal missing contacts", x=0.10, ha="left", y=0.93,
                 fontsize=16, fontweight="bold")
    fig.text(0.10, 0.85, "Synthetic field charge partition · selected fixed controls", color="#38475a")
    ax.axvline(30, color="#38475a", linestyle="--", lw=1)
    ax.text(30.06, -0.45, "30% criterion", color="#38475a", fontsize=9)
    for index, (case, _) in enumerate(rows):
        row = cases[case]
        admissible = row["savings"] is not None
        value = percent(row["savings"] if admissible else row["submitted_only_point"])
        ink = "#254e7a" if admissible else "#ab4328"
        ax.scatter(value, index, marker="o" if admissible else "x", s=48, color=ink, zorder=3)
        near_criterion = 29.5 < value < 30
        ax.text(value + (-0.12 if near_criterion else 0.12), index, f"{value:.2f}%",
                ha="right" if near_criterion else "left", va="center", color=ink, fontsize=9)
    ax.set_yticks(range(len(rows)), [label for _, label in rows])
    ax.invert_yaxis()
    ax.set_xlim(26, 32.4)
    ax.set_xlabel("Savings relative to schedule broadcast (%)")
    ax.set_axisbelow(True)
    ax.grid(axis="x", alpha=0.24)
    ax.spines[["top", "right", "left"]].set_visible(False)
    ax.tick_params(axis="y", length=0, pad=10)
    fig.text(0.43, 0.065, "× shows the submitted arithmetic on a withheld comparison.", color="#ab4328", fontsize=10)
    fig.savefig(output, metadata={"Software": "AgentCottage development evidence"})
    plt.close(fig)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("inventory", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    render(args.first, args.inventory, args.output)

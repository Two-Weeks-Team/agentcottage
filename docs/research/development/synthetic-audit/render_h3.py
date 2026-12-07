"""Render an H3 development figure from the Rust unit-test profile output."""

import argparse
import hashlib
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")

import matplotlib.pyplot as plt


SOURCE = Path(__file__).with_name("profile.tsv")
INK = "#203547"
TEAL = "#16796E"
SAND = "#AC5939"


def rows(profile):
    workload = []
    costs = []
    for line in profile.decode().splitlines():
        label, index, first, second, third = line.split("\t")
        values = list(map(float, (first, second, third)))
        if label == "H3_WORKLOAD":
            workload.append((int(index), *values))
        elif label == "H3_COST":
            costs.append((index, *values))
        else:
            raise ValueError(f"unrecognized unit-test observation {label}")
    if [case[0] for case in workload] != list(range(1, 25)):
        raise ValueError("expected the complete workload sweep")
    if [entry[0] for entry in costs] != ["known_overhead", "missing_overhead"]:
        raise ValueError("expected the known and missing overhead cases")
    return workload, costs


def render(workload, costs, output):
    n, staff, history, current = zip(*workload)
    fig, (timing, costing) = plt.subplots(1, 2, figsize=(12.6, 5.5))
    fig.subplots_adjust(left=.075, right=.955, bottom=.235, top=.69, wspace=.57)
    fig.text(.075, .903, "H3 | Staffing sensitivity to synthetic assumptions", fontsize=21, color=INK, weight="bold")
    fig.text(.075, .843, "Observed unit-test outputs from the three-arm model. No real work episodes.", fontsize=11, color=INK)

    timing.set_title("Modeled intervention time", loc="left", weight="bold", pad=11, color=INK)
    timing.plot(n, staff, color=TEAL, label="Staffed")
    timing.plot(n, history, color=INK, label="History matched")
    timing.plot(n, current, color="#777777", label="Current context")
    timing.axhline(.8 * history[0], color=SAND, linestyle="--", label="80% of history-matched time")
    timing.scatter([10], [staff[9]], color=TEAL, zorder=4)
    timing.annotate("10 cases", (10, staff[9]), xytext=(12, 1.5),
                    arrowprops={"arrowstyle": "-", "color": TEAL}, color=TEAL, fontsize=9)
    timing.set(xlabel="Assigned cases per episode", ylabel="Active minutes per case", ylim=(0, 15),
               xlim=(1, 24), xticks=[1, 5, 10, 15, 20, 24])
    timing.legend(loc="upper right", fontsize=8.25, frameon=False)

    costing.set_title("Cost under extra overhead", loc="left", weight="bold", pad=11, color=INK)
    for y, (_, low, high, comparator) in enumerate(costs):
        costing.hlines(y, low, high, color=TEAL, linewidth=3)
        costing.scatter([low, high], [y, y], color=TEAL, zorder=3)
        costing.axvline(comparator, color=SAND, linestyle="--", linewidth=1, alpha=.65)
        costing.text(high + 1, y + .09, f"{high:g}", color=TEAL, fontsize=9)
        if low < high:
            costing.text(low - 1, y + .09, f"{low:g}", ha="right", color=TEAL, fontsize=9)
    costing.set(xlabel="Minor units per assigned case at 10 cases", xlim=(380, 469), ylim=(1.55, -.65),
                yticks=[0, 1], yticklabels=["Known\noverhead", "Missing\noverhead"], xticks=[380, 400, 420, 445, 465])
    costing.text(.97, .06, "History-matched cost: 445", ha="right", color=SAND, fontsize=8.5,
                 transform=costing.transAxes, bbox={"facecolor": "white", "edgecolor": "none", "pad": 2})

    for axis in (timing, costing):
        axis.grid(alpha=.14)
        for spine in axis.spines.values():
            spine.set_visible(False)
    fig.text(.075, .105, "With the modeled workload, the time threshold first holds at ten cases. Extra or missing cost can change the joint decision.",
             fontsize=9.0, color=INK)
    fig.savefig(output, dpi=170, facecolor="white", metadata={"Description": "H3 synthetic development audit, no human data"})
    plt.close(fig)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    output = parser.parse_args().output
    output.parent.mkdir(parents=True, exist_ok=True)
    data = SOURCE.read_bytes()
    workload, costs = rows(data)
    render(workload, costs, output)
    manifest = {
        "scope": "development_fixture_observation",
        "claim": "h3-conditional-staffing-thresholds",
        "source": "docs/research/development/synthetic-audit/profile.tsv",
        "source_sha256": hashlib.sha256(data).hexdigest(),
        "image": output.name,
        "image_sha256": hashlib.sha256(output.read_bytes()).hexdigest(),
        "renderer": "docs/research/development/synthetic-audit/render_h3.py",
        "matplotlib_version": matplotlib.__version__,
    }
    output.with_suffix(".json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()

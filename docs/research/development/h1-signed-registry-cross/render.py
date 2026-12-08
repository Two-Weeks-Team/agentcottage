"""Render the disclosed synthetic comparison without the relabeled control."""

import json
from pathlib import Path
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def render(source, output):
    summary = json.loads(source.read_bytes())
    assert summary["scope"] == "disclosed_synthetic_signed_registry_cross"
    assert summary["empirical_primary_credit"] == 0
    labels = ("complete", "intermittent", "unavailable")
    chart = [summary["profiles"][label] for label in labels]
    assert all(row["comparisons"] == 3 and not row["registry_issues"] for row in chart)
    adverse = summary["profiles"]["unavailable-as-intermittent"]
    assert adverse["comparisons"] == 0
    colors = ("#047857", "#496483", "#b45309")
    arm_keys = ("candidate", "schedule_broadcast", "frozen_r21")
    arm_labels = ("Candidate", "Frozen schedule broadcast", "Frozen selective")
    fig, ax = plt.subplots(figsize=(8.2, 4.6), layout="constrained")
    indexes = range(len(labels))
    for offset, (arm, label, color) in enumerate(zip(arm_keys, arm_labels, colors, strict=True)):
        rows = [record["charges"][arm] for record in chart]
        bars = ax.bar([index + (offset - 1) * 0.235 for index in indexes], rows, 0.215, label=label, color=color)
        ax.bar_label(bars, fontsize=9, padding=4)
    assert all(record["charges"]["independent_comparator"] == record["charges"]["schedule_broadcast"] for record in chart)
    ax.set_xticks(list(indexes), [label.capitalize() for label in labels])
    ax.set_ylim(0, 36)
    ax.set_yticks([0, 10, 20, 30])
    ax.set_xlabel("Direct registry availability")
    ax.set_ylabel("Charged addressed contacts")
    ax.grid(axis="y", color="#e1e7ee", linewidth=0.7)
    ax.set_axisbelow(True)
    ax.spines[["top", "right"]].set_visible(False)
    ax.legend(loc="upper left", bbox_to_anchor=(0, 1.16), frameon=False, ncol=3, borderaxespad=0)
    fig.suptitle("Signed registry replay on a fixed synthetic 12-root workload", x=0.04, ha="left",
                 fontsize=13, fontweight="semibold")
    fig.supxlabel("The modeled fourth arm also charged 26 per condition. No field observations.", fontsize=9)
    fig.savefig(output, dpi=160, metadata={"Software": "AgentCottage development evidence"})
    plt.close(fig)


if __name__ == "__main__":
    render(*(Path(arg) for arg in sys.argv[1:]))

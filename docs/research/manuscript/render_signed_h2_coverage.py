"""Render coverage and confirmation from one signed H2 development fixture."""

import argparse
import hashlib
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Patch

SOURCE = "docs/research/evidence/independent/signed-linked-capture/first.json"
SOURCE_HEAD = "e5e559ad2bda5e5843ab0081656be096f38455fc"
SOURCE_SHA256 = "b3f4a6117d97c81ab5a8804db6b747f37d1b37bf6ace13c0812a7f91eac544fc"
INK = "#172B3A"
MUTED = "#42566A"
OBSERVED = "#16786E"
MISSING = "#F0C679"


def read_result(source):
    raw = source.read_bytes()
    if hashlib.sha256(raw).hexdigest() != SOURCE_SHA256:
        raise ValueError("signed H2 review source differs from its pinned bytes")
    result = json.loads(raw)
    decisions = result["graded_decision_counts"]
    coverage = result["audited_effect_coverage"]
    assignment_count = coverage["assigned"]
    wrong_effect = result["wrong_effect_report"]
    attributed = wrong_effect["attribution"]["independently_attributed_effect"]
    claimed = wrong_effect["executor"]["confirmation"]
    if (
        attributed != wrong_effect["actual_effect"]
        or not wrong_effect["executor"]["unsupported"]
        or wrong_effect["independent"]["confirmation"] is not None
        or wrong_effect["reference_confirmation"] is not None
    ):
        raise ValueError("wrong-write row no longer has the reviewed attribution and confirmation")
    return {
        "scope": "development_fixture_observation",
        "assigned": assignment_count,
        "source_correct": decisions["source_exact"],
        "execution_grant_correct": decisions["execution_grant_exact"],
        "effect_judgments": coverage["graded"],
        "effects_unresolved": assignment_count - coverage["graded"],
        "wrong_write": {
            "run": wrong_effect["scope"]["run"],
            "claimed_day": claimed["day"],
            "claim_unsupported": True,
            "attributed_day": attributed["day"],
            "independent_confirmation": None,
        },
        "source": {"path": SOURCE, "head": SOURCE_HEAD, "sha256": SOURCE_SHA256},
    }


def render(data, output):
    plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": INK})
    figure = plt.figure(figsize=(10.4, 4.6), facecolor="white")
    assigned = data["assigned"]
    figure.text(0.07, 0.875, "H2 | Decisions and observed effects", fontsize=21, weight="bold")
    figure.text(0.07, 0.80, f"Signed two-arm development fixture · {assigned} assigned runs",
                fontsize=11, color=MUTED)

    axis = figure.add_axes((0.24, 0.24, 0.37, 0.45))
    labels = ("Exact source", "Exact execution grant", "Effect judgment")
    values = (data["source_correct"], data["execution_grant_correct"], data["effect_judgments"])
    axis.barh(labels, values, height=0.45, color=OBSERVED)
    axis.barh(labels[-1], data["effects_unresolved"], left=values[-1], height=0.45, color=MISSING)
    for row, value in enumerate(values):
        axis.text(value - 0.4, row, f"{value}/{assigned}", va="center", ha="right",
                  color="white", fontsize=10, weight="bold")
    axis.invert_yaxis()
    axis.set(xlim=(0, assigned), xticks=range(0, assigned + 1, 6), xlabel="Assigned runs")
    axis.tick_params(length=0, pad=7, labelsize=9)
    axis.spines[:].set_visible(False)
    axis.legend(
        handles=[Patch(color=MISSING, label=f"{data['effects_unresolved']} unresolved read-back")],
        loc="lower right", bbox_to_anchor=(1.02, 1.0), frameon=False, fontsize=9, labelcolor=MUTED,
    )

    wrong = data["wrong_write"]
    figure.text(0.68, 0.69, "Wrong-write control", fontsize=13, weight="bold")
    figure.text(0.68, 0.575, f"Day {wrong['attributed_day']}  ·  actual write attributed", fontsize=10.5, color=OBSERVED)
    figure.text(0.68, 0.49, f"Day {wrong['claimed_day']}  ·  executor claim unsupported", fontsize=10.5, color=MUTED)
    figure.text(0.68, 0.405, "Independent confirmation withheld", fontsize=10.5, color=MUTED)
    figure.text(0.07, 0.065, "Project-internal fixture replay · Source SHA-256 " + SOURCE_SHA256[:16] + "…",
                fontsize=9, color=MUTED)
    figure.savefig(output, dpi=170, metadata={"Description": "Signed H2 development fixture coverage and attribution"})
    plt.close(figure)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--source", type=Path, default=Path(SOURCE))
    args = parser.parse_args()
    data = read_result(args.source)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    render(data, args.output)
    data["image_sha256"] = hashlib.sha256(args.output.read_bytes()).hexdigest()
    data["matplotlib_version"] = matplotlib.__version__
    args.output.with_suffix(".json").write_text(json.dumps(data, indent=2) + "\n")


if __name__ == "__main__":
    main()

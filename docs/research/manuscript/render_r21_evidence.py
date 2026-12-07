"""Render a historical R2.1 evidence figure from the checked result record."""

import argparse
import hashlib
import json
import re
from pathlib import Path

import matplotlib

matplotlib.use("Agg")

import matplotlib.pyplot as plt


SOURCE = Path(__file__).resolve().parents[1] / "2026-12-07-R21-FIRST-RESULT.md"
SOURCE_SHA256 = "b96eb49a63f3bc3fcb56e680cede0689d67563b75d79d1b8eea43f448cf2090c"
CANDIDATE = "4a54d16c42006f2ffdcbcfb36e419efa0b325f38"
SOURCE_HEAD = "911707590b25d3ef649c68aa3000960bfccb7cdc"
CONTROL = "#314B62"
TREATMENT = "#14796F"
INK = "#172B3A"
MUTED = "#475569"


def results():
    raw = SOURCE.read_bytes()
    if hashlib.sha256(raw).hexdigest() != SOURCE_SHA256:
        raise ValueError("Result record differs from the frozen sanitized evidence")
    text = raw.decode()
    budget = re.search(
        r"Selective was exact in (\d+)/(\d+) budget cases without losses and used (\d+) units versus (\d+), "
        r"a ([\d.]+)% reduction against (\d+)%", text
    )
    source = re.search(r"versioned source decisions matched (\d+)/(\d+) versus (\d+)/(\d+) without versioning", text)
    confirmation = re.search(
        r"Independent confirmation had (zero) errors versus (four) for executor claim "
        r"\((three) unsupported and (one) missed\)", text
    )
    if not budget or not source or not confirmation:
        raise ValueError("Expected sanitized result fields are missing")
    exact, paired, selective, broadcast = map(int, budget.groups()[:4])
    observed_reduction, target_reduction = map(float, budget.groups()[4:])
    correct_versioned, n, correct_unversioned, n_control = map(int, source.groups())
    counts = {"zero": 0, "one": 1, "three": 3, "four": 4}
    independent_errors, executor_errors, unsupported, missed = (counts[value] for value in confirmation.groups())
    if n != n_control or executor_errors != unsupported + missed or (
        round(100 * (broadcast - selective) / broadcast, 1) != observed_reduction
    ):
        raise ValueError("Sanitized metrics do not reconcile")
    return {
        "scope": "historical_observed_deterministic_fixture",
        "candidate": CANDIDATE,
        "protocol_version": "2.1",
        "experiment_first_score_utc": "2026-12-07T09:47:53Z",
        "source": SOURCE.name,
        "source_commit": SOURCE_HEAD,
        "source_sha256": SOURCE_SHA256,
        "figure_generator": "docs/research/manuscript/render_r21_evidence.py",
        "h1": {"selective": selective, "broadcast": broadcast, "paired_cases": paired,
               "selective_exact": exact, "reduction_percent": observed_reduction,
               "threshold_percent": target_reduction, "verdict": "unsupported"},
        "h2": {"cases": n, "versioned_exact": correct_versioned, "unversioned_exact": correct_unversioned,
               "independent_confirmation_errors": independent_errors, "executor_claim_errors": executor_errors,
               "unsupported_executor_claims": unsupported, "missed_executor_claims": missed,
               "verdict": "supported_within_fixture"},
    }


def panel(axis, title, subtitle, names, values, ticks, upper):
    axis.set_title(title, loc="left", color=INK, fontweight="bold", fontsize=13, pad=24)
    axis.text(0, 1.025, subtitle, transform=axis.transAxes, fontsize=9, color=MUTED)
    bars = axis.bar([0, 1], values, width=.52, color=[TREATMENT, CONTROL], zorder=3)
    axis.bar_label(bars, padding=5, fontweight="bold", fontsize=11, color=INK)
    axis.set(xlim=(-.6, 1.6), ylim=(0, upper), xticks=[0, 1], xticklabels=names, yticks=ticks)
    axis.tick_params(length=0, labelsize=9)
    axis.grid(axis="y", alpha=.19, zorder=0)
    for spine in axis.spines.values():
        spine.set_visible(False)


def render(data, path):
    plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": INK})
    fig, axes = plt.subplots(1, 3, figsize=(13.6, 5.45))
    fig.subplots_adjust(left=.075, right=.965, bottom=.25, top=.69, wspace=.37)
    fig.text(.075, .91, "AgentCottage | R2.1 sealed results", fontsize=21, fontweight="bold")
    fig.text(.075, .85, "Historical evidence from the independently authored 32-case deterministic fixture", fontsize=11, color=MUTED)
    h1, h2 = data["h1"], data["h2"]
    panel(axes[0], "Dispatch cost", f"Units on {h1['paired_cases']} paired budget cases",
          ["Selective\ninquiry", "Schedule\nbroadcast"], [h1["selective"], h1["broadcast"]], range(0, 31, 5), 31)
    cap = int(h1["broadcast"] * (1 - h1["threshold_percent"] / 100))
    axes[0].axhline(cap, color="#A32835", linestyle="--", linewidth=1.25, zorder=4)
    axes[0].text(.02, .92, f"H1 cap: {cap} units", ha="left", va="top", transform=axes[0].transAxes,
                 color="#A32835", fontsize=8.6)
    panel(axes[1], "Source exactness", f"Correct case decisions out of {h2['cases']}",
          ["Versioned", "Unversioned"], [h2["versioned_exact"], h2["unversioned_exact"]], range(0, 33, 8), 34)
    panel(axes[2], "Confirmation errors", f"Case-level disagreements out of {h2['cases']}",
          ["Independent\nread-back", "Executor\nclaim"], [h2["independent_confirmation_errors"], h2["executor_claim_errors"]],
          range(0, 6), 5.7)
    fig.text(.075, .128, f"H1 reduction: {h1['reduction_percent']:.1f}% (target {h1['threshold_percent']:.0f}%). "
             f"Budget source exactness: {h1['selective_exact']}/{h1['paired_cases']}. "
             f"Executor confirmation errors: {h2['unsupported_executor_claims']} unsupported, {h2['missed_executor_claims']} missed.",
             fontsize=9.7, color=MUTED)
    fig.text(.075, .082, f"Sanitized first-score record · Candidate {CANDIDATE[:7]} · SHA-256 {SOURCE_SHA256[:16]}…", fontsize=8.7, color=MUTED)
    fig.savefig(path, dpi=170, facecolor="white", metadata={"Description": "Verified historical R2.1 fixture aggregates"})
    plt.close(fig)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    output = parser.parse_args().output
    output.parent.mkdir(parents=True, exist_ok=True)
    data = results()
    render(data, output)
    data["image"] = output.name
    data["image_sha256"] = hashlib.sha256(output.read_bytes()).hexdigest()
    data["render_command"] = (
        "python3 docs/research/manuscript/render_r21_evidence.py output/figures/" + output.name
    )
    data["matplotlib_version"] = matplotlib.__version__
    output.with_suffix(".json").write_text(json.dumps(data, indent=2) + "\n")


if __name__ == "__main__":
    main()

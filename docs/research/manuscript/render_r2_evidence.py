"""Render the original R2 historical figure from its pinned sanitized first result."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


SOURCE = Path(__file__).resolve().parents[1] / "R2-FIRST-RESULT.md"
SOURCE_HEAD = "628699fcf3caf4bf8dc06aea52ec981fb0c5f207"
SOURCE_SHA = "a50c0c84fdd56304bec3d403d4bfac6388696151e09f0842e4a41c6098be821f"
CANDIDATE = "73481db4a349425e095f1e1e8ff09e83b06e21ee"
ARMS = ("Selective", "Schedule broadcast", "Unversioned source", "Executor claim")
INK = "#172B3A"
MUTED = "#475569"
TREATMENT = "#14796F"
CONTROL = "#314B62"
THRESHOLD = "#A32835"


def checked_data(source):
    raw = source.read_bytes()
    if sha256(raw).hexdigest() != SOURCE_SHA:
        raise ValueError("R2 summary does not match its frozen digest")
    text = raw.decode()
    table = {}
    for line in text.splitlines():
        fields = [cell.strip() for cell in line.strip("|").split("|")]
        if fields[0] not in ARMS:
            continue
        arm, attempts, source_exact, attribution, grant, confirmation, unauthorized, wrong_day = fields
        unsupported, missed = map(int, confirmation.split("/"))
        starts, effects = map(int, unauthorized.split("/"))
        table[arm] = {
            "contacts": int(attempts), "source_exact": list(map(int, source_exact.split("/"))),
            "effect_attribution_exact": list(map(int, attribution.split("/"))),
            "grant_exact": list(map(int, grant.split("/"))), "unsupported": unsupported, "missed": missed,
            "unauthorized_starts": starts, "unauthorized_effects": effects, "wrong_day_attributed": int(wrong_day),
        }
    budget = re.search(
        r"On the (\d+) granted pairs, (\d+) vs (\d+) requests was a ([\d.]+)% reduction"
        r" for the constructed route mix, below the frozen (\d+)% threshold", text,
    )
    pair_quality = re.search(
        r"and (\d+)/(\d+) source exactness\. Both arms matched (\d+) pairs, "
        r"selective alone matched (four), and broadcast alone matched (four)", text,
    )
    if set(table) != set(ARMS) or budget is None or pair_quality is None:
        raise ValueError("Missing the R2 arm table or primary budget fields")
    pairs, contacts, broadcast = map(int, budget.groups()[:3])
    reduction = float(budget[4])
    threshold = int(budget[5])
    exact, exact_n, both = map(int, pair_quality.groups()[:3])
    gains, losses = ({"four": 4}[word] for word in pair_quality.groups()[3:])
    if (contacts != table["Selective"]["contacts"] or broadcast != table["Schedule broadcast"]["contacts"]
            or exact_n != pairs or exact != both + gains or both + gains + losses > pairs
            or round(100 * (broadcast - contacts) / broadcast, 1) != reduction):
        raise ValueError("R2 published budget fields disagree with the arm table")
    if table["Schedule broadcast"]["contacts"] != table["Unversioned source"]["contacts"]:
        raise ValueError("R2 H2 source comparison requires matching schedule contacts")
    return {
        "scope": "historical observed deterministic fixture",
        "source": "docs/research/R2-FIRST-RESULT.md", "source_commit": SOURCE_HEAD, "source_sha256": SOURCE_SHA,
        "candidate": CANDIDATE, "first_score_utc": "2026-12-07T09:24:52Z", "first_score_exit": 1,
        "h1": {
            "pairs": pairs, "selective_contacts": contacts, "broadcast_contacts": broadcast,
            "observed_reduction_percent": reduction, "target_percent": threshold,
            "integer_contact_cap_at_target": broadcast * (100 - threshold) // 100,
            "selective_exact": exact, "paired_source_losses": losses, "paired_source_gains": gains, "both_exact": both,
            "historical_verdict": "unsupported",
        },
        "h2": {"historical_verdict": "supported within the fixture",
               "confirmation_panel_tallies": "unsupported plus missed, descriptive; first gate used unsupported only"},
        "arms": table,
    }


def panel(axis, title, subtitle, names, values, ticks, upper):
    axis.set_title(title, loc="left", color=INK, fontweight="bold", fontsize=13, pad=23)
    axis.text(0, 1.03, subtitle, transform=axis.transAxes, fontsize=9, color=MUTED)
    bars = axis.bar([0, 1], values, width=0.48, color=[TREATMENT, CONTROL], zorder=3)
    axis.bar_label(bars, padding=5, fontweight="bold", color=INK, fontsize=11)
    axis.set(xlim=(-0.6, 1.6), ylim=(0, upper), xticks=[0, 1], xticklabels=names, yticks=ticks)
    axis.tick_params(length=0, labelsize=9)
    axis.grid(axis="y", alpha=0.19, zorder=0)
    for spine in axis.spines.values():
        spine.set_visible(False)


def render(data, output):
    plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": INK})
    figure, axes = plt.subplots(1, 3, figsize=(13.6, 5.5))
    figure.subplots_adjust(left=0.075, right=0.965, bottom=0.26, top=0.69, wspace=0.37)
    figure.text(0.075, 0.91, "AgentCottage | R2 sealed results", fontsize=21, fontweight="bold")
    figure.text(0.075, 0.85, "Historical evidence from the independently authored 32-case deterministic fixture",
                fontsize=11, color=MUTED)
    budget, arms = data["h1"], data["arms"]
    schedule, unversioned, executor = (arms[name] for name in ARMS[1:])
    cap = budget["integer_contact_cap_at_target"]
    subtitle = f"{budget['pairs']} granted pairs · {budget['target_percent']}% cap {cap} contacts"
    panel(axes[0], "Dispatch cost", subtitle, ["Selective\ninquiry", "Schedule\nbroadcast"],
          [budget["selective_contacts"], budget["broadcast_contacts"]], range(0, 41, 10), 42)
    axes[0].axhline(cap, color=THRESHOLD, linestyle="--", linewidth=1.25, zorder=4)
    panel(axes[1], "Source exactness", f"Correct decisions out of {schedule['source_exact'][1]}",
          ["Versioned", "Unversioned"], [schedule["source_exact"][0], unversioned["source_exact"][0]], range(0, 33, 8), 35)
    panel(axes[2], "Confirmation errors", f"Unsupported plus missed, out of {schedule['effect_attribution_exact'][1]}",
          ["Independent\nread-back", "Executor\nclaim"],
          [schedule["unsupported"] + schedule["missed"], executor["unsupported"] + executor["missed"]], range(0, 6), 5.7)
    figure.text(0.075, 0.137, f"H1 reduction {budget['observed_reduction_percent']:.1f}% · Selective source "
                f"{budget['selective_exact']}/{budget['pairs']} · Paired source losses {budget['paired_source_losses']}",
                fontsize=9.8, color=MUTED)
    figure.text(0.075, 0.098, f"Executor errors {executor['unsupported']} unsupported and {executor['missed']} missed. "
                "The frozen first gate used unsupported confirmations.", fontsize=9.2, color=MUTED)
    figure.text(0.075, 0.057, f"Sanitized first-score record · Candidate {CANDIDATE[:7]} · SHA-256 {SOURCE_SHA[:16]}…",
                fontsize=8.7, color=MUTED)
    figure.savefig(output, dpi=170, facecolor="white", metadata={"Description": "Historical R2 fixture aggregates"})
    plt.close(figure)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--source", type=Path, default=SOURCE)
    args = parser.parse_args()
    data = checked_data(args.source)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    render(data, args.output)
    data["image"] = {"name": args.output.name, "sha256": sha256(args.output.read_bytes()).hexdigest()}
    data["render_command"] = "python3 docs/research/manuscript/render_r2_evidence.py output/figures/AgentCottage-R2-Baseline.png"
    data["matplotlib_version"] = matplotlib.__version__
    args.output.with_suffix(".json").write_text(json.dumps(data, indent=2) + "\n")


if __name__ == "__main__":
    main()

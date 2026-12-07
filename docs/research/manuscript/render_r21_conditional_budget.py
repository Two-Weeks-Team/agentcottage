"""Render the historical R2.1 conditional cost arithmetic as a separate panel."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


SOURCE = Path(__file__).resolve().parents[1] / "2026-12-07-R21-FIRST-RESULT.md"
SOURCE_HEAD = "911707590b25d3ef649c68aa3000960bfccb7cdc"
SOURCE_SHA = "b96eb49a63f3bc3fcb56e680cede0689d67563b75d79d1b8eea43f448cf2090c"
RENDERER = "docs/research/manuscript/render_r21_conditional_budget.py"
INK = "#172B3A"
MUTED = "#475569"
WITHIN_CAP = "#14796F"
OVER_CAP = "#314B62"


def read_arithmetic(source):
    raw = source.read_bytes()
    if sha256(raw).hexdigest() != SOURCE_SHA:
        raise ValueError("R2.1 result differs from the frozen sanitized source")
    text = raw.decode()
    observed = re.search(r"used (\d+) units versus (\d+), a ([\d.]+)% reduction against (\d+)%", text)
    conditional = re.search(
        r"all four valid replies would cost (\d+) units \(([\d.]+)% fewer\), and one missing reply adds its three or four "
        r"eligible routes, yielding (\d+) \(([\d.]+)% fewer\) or (\d+) \(([\d.]+)% fewer\)", text,
    )
    if observed is None or conditional is None:
        raise ValueError("Missing the planned R2.1 conditional calculation or broadcast count")
    realized, broadcast, target = (int(observed[i]) for i in (1, 2, 4))
    base, missing_three, missing_four = (int(conditional[i]) for i in (1, 3, 5))
    cap = broadcast * (100 - target) // 100
    if (missing_three, missing_four) != (base + 3, base + 4):
        raise ValueError("The conditional costs do not reconcile with eligible fallback routes")

    rows = []
    for name, units, fallback in zip(
        ("All four replies valid", "One three-route reply missing", "One four-route reply missing"),
        (base, missing_three, missing_four), (0, 3, 4), strict=True,
    ):
        rows.append({"scenario": name, "candidate_units": units, "fallback_contacts": fallback,
                     "reduction_percent": round(100 * (broadcast - units) / broadcast, 1), "within_contact_cap": units <= cap})
    if [row["reduction_percent"] for row in rows] != [float(conditional[i]) for i in (2, 4, 6)]:
        raise ValueError("The percentages differ from the published conditional calculation")
    return {
        "scope": "conditional_arithmetic",
        "source": "docs/research/2026-12-07-R21-FIRST-RESULT.md",
        "source_head": SOURCE_HEAD,
        "source_sha256": SOURCE_SHA,
        "candidate_head": "4a54d16c42006f2ffdcbcfb36e419efa0b325f38",
        "broadcast_contacts": broadcast,
        "target_percent": target,
        "integer_contact_cap": cap,
        "conditional_rows": rows,
        "separate_historical_observation": {"candidate_units": realized, "broadcast_units": broadcast},
    }


def render(data, output):
    plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": INK})
    figure, axis = plt.subplots(figsize=(11.1, 5.35))
    figure.subplots_adjust(left=0.31, right=0.92, bottom=0.25, top=0.71)
    figure.text(0.073, 0.89, "R2.1 | Conditional registry costs", fontsize=21, fontweight="bold")
    figure.text(0.073, 0.815, "Fixed 12-case budget mix · 26 schedule-only contacts · Conditional arithmetic", fontsize=11, color=MUTED)
    rows = data["conditional_rows"]
    labels = [row["scenario"] for row in rows]
    units = [row["candidate_units"] for row in rows]
    colors = [WITHIN_CAP if row["within_contact_cap"] else OVER_CAP for row in rows]
    bars = axis.barh(labels, units, height=0.49, color=colors, zorder=3)
    axis.invert_yaxis()
    cap = data["integer_contact_cap"]
    axis.axvline(cap, color="#A32835", linestyle="--", linewidth=1.4, zorder=4)
    axis.text(cap, 1.035, f"{data['target_percent']}% cap: {cap}", transform=axis.get_xaxis_transform(),
              ha="center", color="#A32835", fontsize=9)
    for bar, row in zip(bars, rows, strict=True):
        label = f"{row['candidate_units']} ({row['reduction_percent']:.1f}% fewer)"
        axis.text(26.9, bar.get_y() + bar.get_height() / 2, label, ha="right", va="center",
                  fontsize=10, color=INK, fontweight="bold")
    axis.set(xlim=(0, 27), xticks=range(0, 27, 4), xlabel="Charged contacts")
    axis.tick_params(length=0, labelsize=10)
    axis.grid(axis="x", alpha=0.19, zorder=0)
    for edge in axis.spines.values():
        edge.set_visible(False)
    realized = data["separate_historical_observation"]["candidate_units"]
    figure.text(0.073, 0.114, f"The separately recorded first run used {realized} contacts. The bars show the fixed-mix calculation.",
                fontsize=9.7, color=MUTED)
    figure.text(0.073, 0.068, f"Sanitized R2.1 first result · SHA-256 {SOURCE_SHA[:16]}…", fontsize=8.8, color=MUTED)
    figure.savefig(output, dpi=170, facecolor="white", metadata={"Description": "Conditional R2.1 fixed-mix arithmetic"})
    plt.close(figure)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--source", type=Path, default=SOURCE)
    args = parser.parse_args()
    data = read_arithmetic(args.source)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    render(data, args.output)
    data["image"] = {"name": args.output.name, "sha256": sha256(args.output.read_bytes()).hexdigest()}
    data["matplotlib_version"] = matplotlib.__version__
    data["render_command"] = f"python3 {RENDERER} output/figures/AgentCottage-R21-Conditional-Budget.png"
    args.output.with_suffix(".json").write_text(json.dumps(data, indent=2) + "\n")


if __name__ == "__main__":
    main()

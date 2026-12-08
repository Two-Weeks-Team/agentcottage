"""Render the disclosed H2 matrix and writer orders from its first replay."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def description(case):
    if case["observed_day"] is None:
        return "File absent"
    if not case["execution"]["started"]:
        return f"Day {case['observed_day']} retained"
    return f"Day {case['observed_day']} written"


def render(source, output):
    data = json.loads(source.read_bytes())
    matrix = data["matrix"]
    table_rows = []
    for key, label in (("stable", "Stable grant"), ("epoch_advanced", "Epoch advanced"),
                       ("revoked", "Grant revoked"), ("conflicting", "Conflicting grant"),
                       ("restore_old_inquiry", "Regrant with old receipt"),
                       ("restore_new_inquiry", "Regrant with new receipt")):
        case = matrix[key]
        result = case["execution"]
        table_rows.append([label, f"{result['requested_epoch']} → {result['observed_epoch']}",
                           result["grant"], result["legacy_grant_grade"], description(case)])

    authority = data["contention"]["authority_locked_first"]
    effect = data["contention"]["effect_locked_first"]
    rows = [
        f"Authority locks first   ·   {authority['attempt_error']}   ·   "
        f"{authority['after_update']['execution']['grant']} after update   ·   "
        f"{description(authority['after_update'])}",
        f"Effect locks first   ·   {len(effect['contending_writer_errors'])} × "
        f"{effect['contending_writer_errors'][0]} for the updater   ·   "
        f"{description(effect['first_effect'])}   ·   {description(effect['after_refusal'])}",
    ]

    background, ink, muted = "#f6f7fa", "#142b3b", "#415869"
    figure = plt.figure(figsize=(10.2, 5.0), facecolor=background)
    axis = figure.add_axes([0.05, 0.24, 0.9, 0.56])
    axis.axis("off")
    figure.text(0.05, 0.92, "H2 authority at the point of execution", fontsize=20,
                color=ink, weight="bold")
    figure.text(0.05, 0.86, "Disclosed synthetic fixture   ·   All receipts preserve the day 81 source selection",
                fontsize=11, color=muted)
    table = axis.table(cellText=table_rows,
                       colLabels=["Condition", "Epochs\nRequested → current", "Guard reason", "Legacy grade", "File readback"],
                       cellLoc="left", colLoc="left", colWidths=[0.24, 0.24, 0.16, 0.16, 0.20],
                       bbox=[0, 0, 1, 1])
    table.auto_set_font_size(False)
    table.set_fontsize(10)
    for (row, column), cell in table.get_celld().items():
        cell.set_edgecolor(background)
        cell.set_facecolor("#244558" if row == 0 else ("#ffffff" if row % 2 else "#eaf0f4"))
        cell.set_text_props(color="white" if row == 0 else ink,
                            weight="bold" if row == 0 or column == 2 else "normal")
    for i, line in enumerate(rows):
        figure.text(0.05, 0.16 - i * 0.055, line, fontsize=10.5, color=ink)
    figure.text(0.05, 0.045, "Local file readback and SQLite interleavings   ·   Zero empirical primary credit",
                fontsize=9, color=muted)
    figure.savefig(output, dpi=160, metadata={"Software": "AgentCottage development replay"})
    plt.close(figure)


if __name__ == "__main__":
    render(Path(sys.argv[1]), Path(sys.argv[2]))

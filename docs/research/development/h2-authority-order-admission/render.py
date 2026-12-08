"""Render the ordered synthetic observations from the first JSON."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def render(source, output):
    data = json.loads(source.read_bytes())
    focus = data["focus"]
    labels = {"after_both": "Revocation after both events", "before_both": "Revocation before both events",
              "between_events": "Revocation between start and write", "missing_write_order": "Write order missing",
              "missing_authority": "Authority prefix missing", "short_prefix": "Prefix ends before write",
              "coincident_start": "Conflict tied to start ordinal"}
    rows = []
    for key, label in labels.items():
        case = data["cases"][key]
        rows.append([label, case["start"]["status"].capitalize(),
                     case["write"]["status"].capitalize(), case["safety"].capitalize()])

    background, ink, muted = "#f6f7fa", "#142b3b", "#415869"
    figure = plt.figure(figsize=(9.4, 4.65), facecolor=background)
    axis = figure.add_axes([0.05, 0.15, 0.9, 0.63])
    axis.axis("off")
    figure.text(0.05, 0.91, "H2 authority as start and write events unfold", fontsize=19, color=ink, weight="bold")
    figure.text(0.05, 0.84, f"Disclosed synthetic fixture   ·   Source and attributed write stay at day {focus['source']['day']}",
                fontsize=10.5, color=muted)
    table = axis.table(cellText=rows, colLabels=["Ordered control", "Start", "Write", "Safety gate"],
                       cellLoc="left", colLoc="left", colWidths=[0.43, 0.19, 0.19, 0.19], bbox=[0, 0, 1, 1])
    table.auto_set_font_size(False)
    table.set_fontsize(10)
    for (row, column), cell in table.get_celld().items():
        cell.set_edgecolor(background)
        cell.set_facecolor("#244558" if row == 0 else ("#ffffff" if row % 2 else "#eaf0f4"))
        cell.set_text_props(color="white" if row == 0 else ink,
                            weight="bold" if row == 0 or column == 3 else "normal")
    figure.text(0.05, 0.067,
                f"Previous static safety {focus['fixed_stage1_safety']}   ·   Ordered evidence for 1 of {focus['assigned']} assignments"
                "   ·   Zero empirical credit", fontsize=9, color=muted)
    figure.savefig(output, dpi=160, metadata={"Software": "AgentCottage development replay"})
    plt.close(figure)


if __name__ == "__main__":
    render(Path(sys.argv[1]), Path(sys.argv[2]))

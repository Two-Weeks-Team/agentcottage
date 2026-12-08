"""Render the H3 closure chronology controls from the first verified JSON."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def render(source, output):
    data = json.loads(source.read_bytes())
    original = data["original"]
    labels = {"ordered": "Ordered custody", "early_unblind": "Early unblinding",
              "late_assignment": "Assignment committed late", "overlap": "Overlapping times",
              "missing_close": "Missing enrollment close", "multiple_unblinds": "Two unblinding occurrences",
              "tied_tick": "Same clock tick", "early_unblind_missing_close": "Early reveal with missing close"}
    names = {"assessment_before_unblind": "Seal before reveal", "enrollment_close_before_unblind": "Close before reveal",
             "assignment_before_work": "Commit before work", "single_unblind": "One unblinding",
             "queue_before_assessment": "Queue before seal"}
    captions = {"qualified_fixture": "Qualified fixture", "failed": "Failed", "inconclusive": "Inconclusive"}
    rows = []
    for name, label in labels.items():
        row = data["cases"][name]
        failed = "\n".join(names[key] for key in row["failed"]) or "—"
        unresolved = "\n".join(names[key] for key in row["unresolved"]) or "—"
        rows.append([label, captions[row["chronology"]], failed, unresolved])

    background, ink, muted = "#f6f7fa", "#142b3b", "#415869"
    fig = plt.figure(figsize=(10.4, 4.8), facecolor=background)
    fig.text(0.05, 0.91, "H3 blinded assessment needs a verified event order", fontsize=19, color=ink, weight="bold")
    fig.text(0.05, 0.84, "Disclosed synthetic controls   ·   Evaluation and observation bytes stay fixed", fontsize=11, color=muted)
    ax = fig.add_axes([0.05, 0.16, 0.9, 0.63])
    ax.axis("off")
    table = ax.table(cellText=rows, colLabels=["Custody scenario", "Chronology", "Failed check", "Unresolved check"],
                     cellLoc="left", colLoc="left", colWidths=[0.285, 0.17, 0.32, 0.225], bbox=[0, 0, 1, 1])
    table.auto_set_font_size(False)
    table.set_fontsize(10)
    for (row, column), cell in table.get_celld().items():
        cell.set_edgecolor(background)
        cell.set_facecolor("#244558" if row == 0 else ("#ffffff" if row % 2 else "#eaf0f4"))
        cell.set_text_props(color="white" if row == 0 else ink, weight="bold" if row == 0 or column == 1 else "normal")
    fig.text(0.05, 0.085,
             f"{original['assigned_slots']} assigned   ·   {original['joined_evaluations']} joined   ·   "
             f"{original['pending_evaluations']} pending   ·   {original['unsubmitted_slots']} unsubmitted   ·   Zero observed real episodes",
             fontsize=9.5, color=muted)
    fig.savefig(output, dpi=160, metadata={"Software": "AgentCottage development replay"})
    plt.close(fig)


if __name__ == "__main__":
    render(Path(sys.argv[1]), Path(sys.argv[2]))

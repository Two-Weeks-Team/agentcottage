"""Render the native refusal compatibility matrices from the verified fixture."""

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def render(source, output):
    data = json.loads(source.read_bytes())
    background, ink, muted = "#f6f7fa", "#142b3b", "#415869"
    figure = plt.figure(figsize=(9.6, 4.0), facecolor=background)
    figure.text(0.05, 0.89, "An M2 refusal can fit both signed requests", fontsize=20, color=ink, weight="bold")
    figure.text(0.05, 0.81, "Disclosed local fixtures   ·   Native time and preparation compatibility", fontsize=11, color=muted)

    for x, name, heading in ((0.05, "retained_same_second", "Same denial second"),
                             (0.53, "later_second", "Different denial seconds")):
        row = data["cases"][name]
        figure.text(x, 0.70, heading, fontsize=13, color=ink, weight="bold")
        axis = figure.add_axes([x, 0.30, 0.42, 0.35])
        axis.axis("off")
        rows = [[f"Refusal slot {i}", *("Fits" if e else "Excludes" for e in edges)]
                for i, edges in enumerate(row["compatibility_matrix"], start=1)]
        table = axis.table(cellText=rows, colLabels=["Observed slot", "Request A", "Request B"],
                           cellLoc="left", colLoc="left", colWidths=[0.43, 0.28, 0.29], bbox=[0, 0, 1, 1])
        table.auto_set_font_size(False)
        table.set_fontsize(10)
        for (r, _), cell in table.get_celld().items():
            cell.set_edgecolor(background)
            cell.set_facecolor("#244558" if r == 0 else ("#ffffff" if r == 1 else "#eaf0f4"))
            cell.set_text_props(color="white" if r == 0 else ink, weight="bold" if r == 0 else "normal")
        figure.text(x, 0.23,
                    f"Unique signed envelopes: {row['unique_native_refusals']}   ·   Possible pairings: {row['compatible_bijections']}",
                    color=ink, fontsize=10)
        figure.text(x, 0.17, f"Separate observer bindings verified: {row['verified_observer_bindings']}",
                    color=muted, fontsize=10)
    figure.text(0.05, 0.07, "Two occurrence slots per fixture   ·   Zero paired-device observations", fontsize=9, color=muted)
    figure.savefig(output, dpi=160, metadata={"Software": "AgentCottage development replay"})
    plt.close(figure)


if __name__ == "__main__":
    render(Path(sys.argv[1]), Path(sys.argv[2]))

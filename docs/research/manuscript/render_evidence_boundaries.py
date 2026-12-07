"""Render the inquiry admission and successor recovery development fixtures."""

from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile

import matplotlib

matplotlib.use("Agg")
matplotlib.rcParams["font.family"] = "DejaVu Sans"
import matplotlib.pyplot as plt


def table(ax, title, heading, rows, widths):
    ax.axis("off")
    ax.set_title(title, loc="left", fontsize=13, fontweight="bold", pad=14, color="#172637")
    grid = ax.table(cellText=rows, colLabels=heading, colWidths=widths, cellLoc="left", colLoc="left",
                    bbox=(0, 0, 1, 1))
    grid.auto_set_font_size(False)
    grid.set_fontsize(10)
    for (row, _), cell in grid.get_celld().items():
        cell.set_linewidth(0)
        cell.PAD = .075
        cell.set_facecolor("#e5ebf2" if row == 0 else "#f3f6f9" if row % 2 == 1 else "white")
        cell.get_text().set_color("#172637")
        if row == 0:
            cell.get_text().set_fontweight("bold")


def main():
    reached_path, receipts, composed_path, m2_path, output = (Path(arg) for arg in sys.argv[1:])
    reached, composed, m2 = (json.loads(path.read_bytes()) for path in (reached_path, composed_path, m2_path))
    with tarfile.open(receipts, "r:gz") as archive:
        raw = archive.extractfile("reached/stdout.json").read()
    assert sha256(raw).hexdigest() == reached["reached"]["stdout_sha256"]
    scored, = (row for row in json.loads(raw)["report"]["cells"] if row["arms"])
    matched = reached["physical_attempts"]
    unresolved = reached["h2_audit_unresolved"]
    effects = reached["h2_assigned"]
    omission = composed["omitted_batch_attempt"]
    m2_trial = m2["trials"]["release"]
    assert reached["wrong_profile"]["same_h2"] and reached["wrong_profile"]["same_charged_attempts"]
    assert omission["h1_grade"] is omission["h2_grade"] is None
    assert m2_trial["identical_pair_after_revocation"] and m2_trial["no_stdout_on_refusal"]

    heading_a = ["Delivery and accounting condition", "Confirmed / matched\nphysical attempts", "H1 comparisons",
                 "H2 effect audit"]
    rows_a = [["Reached proof, matching inputs", f"{matched} / {matched}", str(len(scored["compared"])),
               f"{effects} assigned, {unresolved} unresolved"],
              ["Reached proof, wrong profile", f"{matched} / {matched}", str(reached["wrong_profile"]["comparisons"]),
               f"{effects} assigned, {unresolved} unresolved"],
              ["Partial preload, batch charge omitted", f'{omission["coverage"]["confirmed_attempts"]} / '
               f'{omission["coverage"]["matched_attempts"]}', "Withheld", "Withheld"]]
    heading_b = ["Local M2 command and state", "Exit", "Recovered historical evidence"]
    rows_b = [["Recover before origin records acceptance", str(m2_trial["recover_before_record_exit"]), "No receipt"],
              ["Recover after origin records acceptance", str(m2_trial["original_recover_exit"]), "Original signed pair"],
              ["Recover after revocation and input removal", str(m2_trial["historical_recover_exit"]), "Same original pair"],
              ["Request a fresh release after revocation", str(m2_trial["new_release_after_revocation_exit"]), "No receipt"]]
    figure, axes = plt.subplots(2, 1, figsize=(10.5, 5), dpi=160, gridspec_kw={"height_ratios": [4, 5]})
    figure.subplots_adjust(left=.055, right=.945, top=.78, bottom=.105, hspace=.42)
    figure.text(.055, .928, "Evidence boundaries in AgentCottage", fontsize=20, fontweight="bold", color="#172637")
    figure.text(.055, .875, "Local development fixtures with synthetic assignments and role keys",
                fontsize=11, color="#43576a")
    table(axes[0], "H1 and H2 comparison admission", heading_a, rows_a, [.38, .19, .16, .27])
    table(axes[1], "M2 successor receipt recovery", heading_b, rows_b, [.51, .11, .38])
    figure.text(.055, .04, "Observed target effects and recipient delivery on the paired Macs remain open.",
                fontsize=10, color="#43576a")
    output.mkdir(parents=True, exist_ok=True)
    figure.savefig(output / "AgentCottage-Evidence-Boundaries.png", metadata={"Software": "Matplotlib 3.10.8"})
    values = {"scope": "local_development_fixtures", "panels": {"h1_h2": {"columns": heading_a, "rows": rows_a},
              "m2": {"columns": heading_b, "rows": rows_b}},
              "source_sha256": {str(path): sha256(path.read_bytes()).hexdigest()
                                for path in (reached_path, receipts, composed_path, m2_path)}}
    (output / "AgentCottage-Evidence-Boundaries.json").write_text(json.dumps(values, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()

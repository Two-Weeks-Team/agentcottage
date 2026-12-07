"""Derive the evidence figure and compact result from every archived profile."""

from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile

import matplotlib
matplotlib.use("Agg")
matplotlib.rcParams["font.family"] = "DejaVu Sans"
import matplotlib.pyplot as plt

MODES = ("route", "partial_preload", "full_preload")
LABELS = ("Route delivery", "Two roots preloaded", "Four roots preloaded")
COLORS = ("#a13e22", "#176b87", "#5b3491")


def stats(rows):
    return {"profiles": len(rows), "passed": sum(row["passed"] for row in rows),
            "min": min(row["charged"] for row in rows), "max": max(row["charged"] for row in rows)}


def main():
    archive, output = (Path(arg) for arg in sys.argv[1:])
    rows, members = [], {}
    with tarfile.open(archive, "r:gz") as handle:
        for erased in (1, 2, 3):
            member = f"{erased}/profiles.json"
            raw = handle.extractfile(member).read()
            members[member] = sha256(raw).hexdigest()
            rows.extend(json.loads(raw))
    by_profile = {(row["mode"], row["mask"], row["erased_witness"]): row for row in rows}
    expected = {(mode, mask, erased) for mode in MODES for mask in range(16) for erased in (1, 2, 3)}
    controls = {(mode, 15, 1) for mode in ("foreign_preload", "undistributed")}
    assert len(by_profile) == len(rows) and by_profile.keys() == expected | controls
    assert all(row["source_exact"] == 12 and row["paired_source_losses"] == row["grant_errors"] == 0
               and row["broadcast"] == 26 and row["charged"] == row["inquiry"] + row["preparation"]
               and len(row["decisions"]) == 12 for row in rows)
    summary = {"source_profiles": members, "case_pairs": len(rows) * 12,
               "observed_preparation_calls": sum(row["preparation"] for row in rows),
               "broadcast_contacts": 26, "max_candidate_contacts_for_30_percent": 18,
               "modes": {}, "controls": {key[0]: stats([by_profile[key]]) for key in sorted(controls)}}
    chart, plot = plt.subplots(figsize=(9.25, 5.25), dpi=160, layout="constrained")
    for mode, label, color in zip(MODES, LABELS, COLORS):
        compared = [row for row in rows if row["mode"] == mode]
        per_loss = {
            lost: stats([row for row in compared if row["mask"].bit_count() == lost])
            for lost in range(5)
        }
        summary["modes"][mode] = {**stats(compared), "by_missing_first_attachments": per_loss}
        minimum = [per_loss[lost]["min"] for lost in range(5)]
        maximum = [per_loss[lost]["max"] for lost in range(5)]
        plot.fill_between(range(5), minimum, maximum, color=color, alpha=0.19)
        plot.plot(range(5), maximum, color=color, marker="o",
                  label=f"{label} · {sum(row['passed'] for row in compared)}/48 pass")
    plot.axhline(26, color="#64748b", linewidth=1)
    plot.text(4, 26.2, "Schedule broadcast · 26 contacts", ha="right", va="bottom", color="#334155")
    plot.axhline(18.2, color="#334155", linestyle="--", linewidth=1)
    plot.text(4, 18.43, "30% threshold", ha="right", va="bottom", color="#334155")
    plot.set_title("Early delivery retained the 30% reduction across proof losses", loc="left",
                   fontweight="bold", fontsize=15, pad=24)
    plot.text(0, 1.025, "Public synthetic profiles · 12/12 sources correct in every run",
              transform=plot.transAxes, fontsize=10, color="#334155")
    plot.set(xlim=(-0.18, 4.18), ylim=(11.8, 27.2), xticks=range(5),
             ylabel="Charged candidate contacts", xlabel="Missing attachments on first routes")
    plot.grid(axis="y", alpha=0.23)
    plot.spines[["right", "top"]].set_visible(False)
    plot.legend(loc="upper left", bbox_to_anchor=(0, -0.17), ncols=3, frameon=False, fontsize=9)
    png = output / "h1-batch-delivery.png"
    chart.savefig(png, metadata={"Software": "Matplotlib 3.10.8"})
    summary["png_sha256"] = sha256(png.read_bytes()).hexdigest()
    (output / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()

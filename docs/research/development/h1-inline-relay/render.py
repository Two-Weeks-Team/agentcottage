"""Compare the retained addressed counts and render the same observations."""

import json
import sys
import tarfile
from hashlib import sha256
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
matplotlib.rcParams["font.family"] = "DejaVu Sans"
import matplotlib.pyplot as plt


def indexed_rows(path, field, value):
    with tarfile.open(path, "r:gz") as archive:
        rows = [
            row for erased in (1, 2, 3)
            for row in json.load(archive.extractfile(f"{erased}/profiles.json"))
            if row[field] == value
        ]
    indexed = {(row["erased_witness"], row["mask"]): row for row in rows}
    assert len(indexed) == len(rows)
    return indexed


def main():
    previous, current, out = map(Path, sys.argv[1:])
    separate = indexed_rows(previous, "mode", "route")
    inline = indexed_rows(current, "condition", "inline")
    separate_control = indexed_rows(current, "condition", "separate")[(1, 3)]
    undistributed = indexed_rows(current, "condition", "undistributed")[(1, 3)]
    assert separate.keys() == inline.keys() == {(role, mask) for role in (1, 2, 3) for mask in range(16)}
    assert separate_control["charged"] == 19 and undistributed["charged"] == 26
    assert all(separate[key]["charged"] == row["charged"] + 1 and row["broadcast"] == 26
               and row["exact_per_arm"] == 12 and row["paired_source_losses"] == row["inquiry_grant_errors"] == 0
               for key, row in inline.items())
    by_loss = []
    for count in range(5):
        keys = [key for key in inline if key[1].bit_count() == count]
        groups = [[arm[key]["charged"] for key in keys] for arm in (inline, separate)]
        assert all(len(set(contacts)) == 1 for contacts in groups)
        by_loss.append({"lost": count, "profiles": len(keys), "inline": groups[0][0], "separate": groups[1][0]})
    figure, plot = plt.subplots(figsize=(8.7, 4.7), dpi=160, layout="constrained")
    for field, color, label in [("separate", "#a1412a", "Separate preparation call (historical)"),
                                ("inline", "#166b83", "Assembly within the reached reply")]:
        plot.plot(range(5), [row[field] for row in by_loss], "o-", color=color, label=label)
    plot.axhline(18.2, color="#334155", linestyle="--", linewidth=1, label="30% reduction threshold")
    plot.axhline(26, color="#94a3b8", linewidth=1, label="Schedule broadcast (26)")
    plot.axvspan(-0.25, 2.25, color="#166b83", alpha=0.06)
    plot.set_title("Reply assembly met the budget with up to two missing attachments",
                   loc="left", fontsize=13, fontweight="bold", pad=10)
    plot.set(xlim=(-0.22, 4.22), ylim=(14.8, 27), xticks=range(5), yticks=[16, 18, 20, 22, 24, 26],
             xlabel="Missing first-route attachments", ylabel="Charged contacts per 12-case profile")
    plot.spines[["top", "right"]].set_visible(False)
    plot.grid(axis="y", alpha=0.2)
    plot.legend(loc="upper left", bbox_to_anchor=(0, -0.21), ncols=2, frameon=False, fontsize=9)
    figure.text(0.067, 0.92, "Public synthetic workload. All source decisions were exact.", fontsize=9, color="#334155")
    png = out / "h1-inline-relay.png"
    figure.savefig(png, metadata={"Software": "Matplotlib 3.10.8"})
    summary = {
        "by_missing_first_attachment": by_loss,
        "in_envelope_passed": sum(row["budget_pass"] for row in inline.values()),
        "in_envelope_total": sum(key[1].bit_count() <= 2 for key in inline),
        "stress_profiles": sum(key[1].bit_count() > 2 for key in inline),
        "local_witness_operations": sum(row["local_witness_operations"] for row in inline.values())
            + separate_control["local_witness_operations"],
        "separately_addressed_control": separate_control["charged"],
        "all_attachments_missing_control": undistributed["charged"],
        "case_pairs": 12 * (len(inline) + 2),
        "broadcast_contacts": 26,
        "primary_profiles_qualified": 0,
        "png_sha256": sha256(png.read_bytes()).hexdigest(),
    }
    (out / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()

"""Render the exact-scored H1 contact totals for one public profile."""

from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile

import matplotlib
matplotlib.use("Agg")
matplotlib.rcParams["font.family"] = "DejaVu Sans"
import matplotlib.pyplot as plt


def read_score(archive, member):
    with tarfile.open(archive, "r:gz") as handle:
        raw = handle.extractfile(member).read()
    report = json.loads(raw)
    cell, = [row for row in report["report"]["cells"] if row["arms"]]
    return cell, {
        "member": member,
        "sha256": sha256(raw).hexdigest(),
        "candidate": cell["arms"]["candidate"]["charged"],
        "broadcast": cell["arms"]["schedule_broadcast"]["charged"],
        "exact": cell["arms"]["candidate"]["exact"],
        "preparation": len(report["proof"]["metered_preparation_attempts"]),
        "profile_disposition": cell["disposition"],
    }


def main():
    archive, previous, output = (Path(arg) for arg in sys.argv[1:])
    old, old_input = read_score(previous, "proof-replayed/stdout.json")
    batch, batch_input = read_score(archive, "one-batch/admitted/stdout.json")
    refresh, refresh_input = read_score(archive, "with-refresh/admitted/stdout.json")
    assert old["key"] == batch["key"] == refresh["key"]
    sources = [batch_input, refresh_input, old_input]
    assert all(row["broadcast"] == 26 and row["exact"] == 12 for row in sources)
    figure, chart = plt.subplots(figsize=(9.4, 4.8), dpi=160, layout="constrained")
    chart.set_title("One addressed batch met the contact target", loc="left",
                    fontweight="bold", fontsize=17, pad=26)
    chart.text(0, 1.03, "One public synthetic profile · 12/12 sources correct in each candidate run",
               transform=chart.transAxes, fontsize=10, color="#334155")
    tags = ["One shared batch", "Shared batch + refresh", "Five individual preparations", "Schedule broadcast"]
    prep = [row["preparation"] for row in sources] + [0]
    inquiry = [row["candidate"] - row["preparation"] for row in sources] + [batch_input["broadcast"]]
    chart.barh(tags, inquiry, color="#176b87", height=0.56, label="Schedule inquiry")
    chart.barh(tags, prep, left=inquiry, color="#e09946", height=0.56, label="Preparation")
    chart.axvline(18.2, color="#475569", linestyle="--", linewidth=1.15, label="30% reduction threshold")
    for index, (base, added) in enumerate(zip(inquiry, prep)):
        total = base + added
        annotation = str(total)
        if index < len(sources):
            annotation += f"  ({(26 - total) / 26:.1%} fewer)"
        chart.text(total + 0.35, index, annotation, va="center", color="#0f172a", fontsize=10)
    chart.set_xlim(0, 30)
    chart.invert_yaxis()
    chart.set_xlabel("Charged contacts")
    chart.set_axisbelow(True)
    chart.grid(axis="x", color="#e2e8f0")
    chart.tick_params(axis="both", length=0)
    chart.spines[["top", "right", "left", "bottom"]].set_visible(False)
    chart.legend(loc="upper center", bbox_to_anchor=(0.5, -0.16), frameon=False, ncols=3)
    path = output / "h1-batch-contacts.png"
    figure.savefig(path, metadata={"Software": "Matplotlib 3.10.8"})
    receipt = {"schema": "agentcottage.h1.batch-figure.v1",
               "single_batch": batch_input, "separate_refresh": refresh_input,
               "pr35_individual_preparation": old_input, "png_sha256": sha256(path.read_bytes()).hexdigest()}
    (output / "figure-evidence.json").write_text(json.dumps(receipt, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()

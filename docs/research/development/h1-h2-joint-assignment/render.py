from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

archive, output = (Path(arg) for arg in sys.argv[1:])
archive_digest = sha256(archive.read_bytes()).hexdigest()
assert archive_digest == "ca06969fddadb9095899518780e48ff54426f7060c602d5f1be83808e54665e9"
with tarfile.open(archive, "r:gz") as container:
    with container.extractfile("joined/stdout.json") as entry:
        score_bytes = entry.read()
    with container.extractfile("joined/source.json") as entry:
        source_capture = json.load(entry)
score = json.loads(score_bytes)
assert score["scope"] == "synthetic_shared_inquiry_and_effect_capture"
cell, = (cell for cell in score["report"]["cells"] if cell["arms"])
costs = [cell["arms"][arm]["charged"] for arm in ("candidate", "schedule_broadcast")]
exact = [cell["arms"][arm]["exact"] for arm in ("candidate", "schedule_broadcast")]
rows = score["joint"]["effect_audit"]["rows"]
counts = Counter(row["status"] for row in rows)
wrong, = (row for row in rows if row.get("wrong_day_attributed_independently"))
assert wrong["source_exact"] and wrong["actual_effect"] == wrong["attribution"]["independently_attributed_effect"]
terminal_text, = (process["terminal_json"] for process in source_capture["processes"]
                  if process["run"] == wrong["scope"]["run"])
terminal = json.loads(terminal_text)
assert terminal["case_id"] == wrong["scope"]["case"]
source_day = terminal["source"]["day"]
written_day = wrong["actual_effect"]["day"]
states = ("verified_write", "verified_absence", "unresolved")
colors = ("#206357", "#93a4b2", "#af601f")
plt.rcParams.update({"font.family": "DejaVu Sans", "axes.spines.top": False, "axes.spines.right": False,
                     "axes.spines.left": False, "axes.spines.bottom": False, "text.color": "#14283d",
                     "axes.labelcolor": "#14283d", "xtick.color": "#3d5065", "ytick.color": "#3d5065"})
fig, (inquiry, audit) = plt.subplots(1, 2, figsize=(11, 4.5), dpi=170,
                                    gridspec_kw={"width_ratios": (1, 1.13)})
fig.patch.set_facecolor("#fefefd")
fig.subplots_adjust(left=.15, right=.96, top=.71, bottom=.32, wspace=.47)
fig.text(.047, .918, "AgentCottage shared inquiry and effect capture", fontsize=20, weight="bold")
fig.text(.049, .85, "One disclosed synthetic profile  ·  48 assigned fixture runs", fontsize=10.5, color="#526273")
inquiry.set_title("Charged inquiry contacts", loc="left", fontsize=12, weight="bold", pad=12)
inquiry.barh([1, 0], costs, color=["#206357", "#8194a6"], height=.46)
inquiry.set_yticks([1, 0], ["Candidate", "Schedule broadcast"], fontsize=9.3)
inquiry.tick_params(axis="y", length=0)
inquiry.set_xlim(0, 31)
inquiry.set_xticks([0, 6, 12, 18, 24, 30])
inquiry.grid(axis="x", alpha=.22)
inquiry.set_axisbelow(True)
for position, value in zip([1, 0], costs):
    inquiry.text(value + .8, position, str(value), va="center", fontsize=11, weight="bold")
reduction = (costs[1] - costs[0]) / costs[1]
inquiry.text(0, -.40, f"{reduction:.1%} fewer contacts · {exact[0]}/12 exact for each arm",
             transform=inquiry.transAxes, fontsize=10, weight="bold")
audit.set_title("Read-back findings", loc="left", fontsize=12, weight="bold", pad=12)
audit.set_xlim(0, len(rows))
audit.set_ylim(-.6, 1)
audit.axis("off")
left = 0
for idx, (state, color) in enumerate(zip(states, colors)):
    count = counts[state]
    audit.barh(.64, count, left=left, color=color, height=.36)
    audit.text(0, .26 - idx * .28, f"{count}", color="#14283d", weight="bold", fontsize=12, va="center")
    audit.text(5, .26 - idx * .28, state.replace("_", " ").capitalize(), fontsize=10, va="center")
    left += count
audit.text(0, -.40, f"Selected day {source_day} · audit attributed day {written_day}",
           transform=audit.transAxes, fontsize=10, weight="bold")
fig.text(.049, .065, "Evidence scope: local synthetic development. The full H1 matrix and live endpoints remain open.",
         fontsize=9.3, color="#526273")
output.mkdir(parents=True, exist_ok=True)
head = "d69e1222d8840679f6dd5fb28112e2d82f91c818"
image = output / "shared-inquiry-and-effects.png"
fig.savefig(image, facecolor=fig.get_facecolor(), metadata={"Software": "Matplotlib 3.10.8"})
receipt = {
    "scope": score["scope"], "exact_evidence_head": head,
    "source_archive": "docs/research/development/h1-h2-joint-assignment/first.tar.gz",
    "archive_sha256": archive_digest,
    "source_member": "joined/stdout.json", "score_sha256": sha256(score_bytes).hexdigest(),
    "originating_terminal_sha256": sha256(terminal_text.encode()).hexdigest(),
    "figure_sha256": sha256(image.read_bytes()).hexdigest(),
    "contacts": dict(zip(("candidate", "schedule_broadcast"), costs)),
    "scoped_readback_status": dict(counts), "correct_selection_day": source_day,
    "independently_attributed_day": written_day, "run": wrong["scope"]["run"],
    "matplotlib": matplotlib.__version__,
}
(output / "figure-evidence.json").write_text(json.dumps(receipt, sort_keys=True, indent=2) + "\n")

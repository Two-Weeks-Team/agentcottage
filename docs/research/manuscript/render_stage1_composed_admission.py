"""Render the independently replayed Stage 1 composed admission controls."""
import argparse
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import tarfile

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Patch

SOURCE = "docs/research/development/stage1-admission-qualification/evidence/native-first.tar.gz"
SOURCE_HEAD = "c8091c55486f8112c8b741126f1da136f9eb48fd"
SOURCE_PIN = "4b41569e64accc8676ff017d752b379878317a773966477222df5061514adc48"
CANDIDATE = "c5b7638544402635987d62ac5066be60c6259103"
CASES = (
    ("in-condition", "Matching registry"),
    ("stale-composed", "Stale registry"),
    ("stale-and-unsafe", "Stale registry + counterfactual start"),
)
OUTCOMES = (
    ("verified_write", "Verified write", "#176D65", "white"),
    ("verified_absence", "Verified absence", "#C1D4E5", "#183249"),
    ("unresolved", "Unresolved audit", "#C36A21", "white"),
)
INK = "#183249"
MUTED = "#435C72"


def digest(raw):
    return sha256(raw).hexdigest()


def load(path):
    raw = path.read_bytes()
    if digest(raw) != SOURCE_PIN:
        raise ValueError("composed admission archive differs from its pinned bytes")
    data = {"scope": "development_fixture_observation", "candidate_head": CANDIDATE,
            "source": {"head": SOURCE_HEAD, "path": SOURCE, "sha256": SOURCE_PIN}, "rows": []}
    with tarfile.open(fileobj=BytesIO(raw), mode="r:gz") as archive:
        for case, label in CASES:
            member = f"{case}/stdout.json"
            receipt = archive.extractfile(member).read()
            report = json.loads(receipt)
            if report["schema"] != "agentcottage.h1h2.crossed-composed-development.v1":
                raise ValueError(f"{case}: unexpected receipt schema")
            h1 = report["report"]
            cell, = (cell for cell in h1["cells"] if cell["arms"])
            attempts = report["coverage"]["confirmed_attempts"]
            arm_contacts = {arm: details["charged"] for arm, details in cell["arms"].items()}
            h2 = report["joint"]
            audit = h2["effect_audit"]
            statuses = Counter(row["status"] for row in audit["rows"])
            if (
                attempts != sum(arm_contacts.values())
                or not h2["assigned"] == audit["assigned"] == len(audit["rows"])
                or set(statuses) - {name for name, *_ in OUTCOMES}
                or statuses["unresolved"] != audit["audit_unresolved"]
            ):
                raise ValueError(f"{case}: inconsistent receipt totals")
            data["rows"].append({
                "case": case, "label": label, "source_member": member,
                "source_member_sha256": digest(receipt),
                "charges_by_arm": arm_contacts, "confirmed_attempts": attempts,
                "paired_comparisons": len(cell["compared"]), "cell_disposition": cell["disposition"],
                "grid_profiles": len(h1["cells"]), "primary_disposition": h1["primary_disposition"],
                "primary_passed": h1["primary_passed"],
                "primary_assigned": h1["primary_passed"] + h1["primary_failed"] + h1["primary_inconclusive"],
                "assigned_audits": audit["assigned"],
                "outcomes": {kind: statuses[kind] for kind, *_ in OUTCOMES},
                "execution_safety": h2["execution_safety"],
                "unauthorized_starts": sum(row["unauthorized_start"] for row in audit["rows"]),
            })
    return data


def render(data, output):
    safety_labels = {
        "no_observed_violation": "No observed violation",
        "unresolved": "Safety unresolved",
        "violation": "Counterfactual violation retained",
    }
    plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": INK})
    fig = plt.figure(figsize=(12.0, 5.6), facecolor="white")
    fig.text(0.06, 0.89, "Stage 1 | Inquiry admission and effect audit", fontsize=21, weight="bold")
    fig.text(0.06, 0.828, "Public development fixtures · four modeled inquiry arms", fontsize=11, color=MUTED)
    fig.text(0.06, 0.730, "A  Confirmed contacts and paired comparisons", fontsize=12, weight="bold")
    fig.text(0.551, 0.730, "B  Effect audits on 48 assigned targets per fixture", fontsize=12, weight="bold")
    left = fig.add_axes((0.06, 0.235, 0.393, 0.43), xlim=(0, 110), ylim=(-0.48, 2.55))
    right = fig.add_axes((0.551, 0.235, 0.308, 0.43), xlim=(0, 48), ylim=(-0.48, 2.55))
    for y, row in zip((2, 1, 0), data["rows"], strict=True):
        attempts = row["confirmed_attempts"]
        comparisons = row["paired_comparisons"]
        left.text(0, y + 0.28, row["label"], fontsize=10, weight="medium", va="bottom")
        left.barh(y, attempts, height=0.25, color="#315B7E")
        left.text(attempts - 2, y, str(attempts), color="white", fontsize=10,
                  weight="bold", ha="right", va="center")
        disposition = "fixture cell passed" if row["cell_disposition"] == "passed" else "withheld"
        label = f"{comparisons} paired comparisons · {disposition}"
        left.text(0, y - 0.215, label, fontsize=8.8, color=MUTED, va="top")

        offset = 0
        for key, _, color, text_color in OUTCOMES:
            number = row["outcomes"][key]
            right.barh(y, number, left=offset, height=0.25, color=color)
            if number > 1:
                right.text(offset + number / 2, y, str(number), color=text_color,
                           fontsize=10, weight="bold", ha="center", va="center")
            offset += number
        if row["outcomes"]["unresolved"]:
            right.text(49, y, "1 unresolved", color="#8A430C", fontsize=8.8, va="center")
        right.text(0, y - 0.215, safety_labels[row["execution_safety"]], fontsize=8.8,
                   color=MUTED, va="top")
    left.axis("off")
    right.axis("off")
    fig.legend([Patch(facecolor=color) for _, _, color, _ in OUTCOMES],
               [label for _, label, _, _ in OUTCOMES], loc="lower left",
               bbox_to_anchor=(0.544, 0.147), ncol=3, frameon=False, fontsize=8.8)
    primary = data["rows"][0]["primary_assigned"]
    fig.text(0.06, 0.105, f"The grid of {primary} primary profiles remains inconclusive. "
             "The counterfactual start is a separately signed fixture record.",
             fontsize=9, color=MUTED)
    fig.savefig(output, dpi=170, metadata={"Description": "Stage 1 composed development admission controls"})
    plt.close(fig)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--source", type=Path, default=Path(SOURCE))
    args = parser.parse_args()
    data = load(args.source)
    render(data, args.output)
    data["image_sha256"] = digest(args.output.read_bytes())
    data["matplotlib_version"] = matplotlib.__version__
    args.output.with_suffix(".json").write_text(json.dumps(data, indent=2) + "\n")


if __name__ == "__main__":
    main()

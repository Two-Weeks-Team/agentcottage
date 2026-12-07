"""Render the independently replayed H1 transport and source controls."""

import argparse
import hashlib
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

SOURCE_SCOPE = (
    "docs/research/development/h1-reply-evidence-scope/first.json",
    "7c75c035cdc546c3b9d15bfc6b4df516c1e21748",
    "44f73d5de7ddb43662257e0c9d715aa6acc17c2699637ffd80a94db8fb9cd6b1",
)
DISPATCH_ORDER = (
    "docs/research/evidence/independent/h1-dispatch-order/first.json",
    "08cf23197ee55c6c0c69a877fdc12921a3c86644",
    "852aa43c83b91d8e0936a78fe127d1469aa7721f507fdf35be8de645b7a527f4",
)
INK = "#172B3A"
MUTED = "#42566A"
ACCEPTED = "#16786E"
WITHHELD = "#A05017"


def pinned_result(root, source):
    path, head, digest = source
    raw = (root / path).read_bytes()
    if hashlib.sha256(raw).hexdigest() != digest:
        raise ValueError(f"source SHA-256 mismatch: {path}")
    return json.loads(raw), {"path": path, "head": head, "sha256": digest}


def build_data(root):
    fixed, fixed_pin = pinned_result(root, SOURCE_SCOPE)
    order, order_pin = pinned_result(root, DISPATCH_ORDER)
    source_rows = []
    for name, label in (("control", "Original submission"), ("variant", "One source changed")):
        record = fixed[name]
        source_rows.append({
            "label": label,
            "exact": record["candidate_exact"],
            "assigned_in_cell": 12,
            "confirmed_attempts": record["coverage"]["confirmed_attempts"],
            "candidate_contacts": record["candidate_charges"],
        })

    order_rows = []
    for name, label in (
        ("reversed-preparations", "Reversed preparations"),
        ("contradictory-dispatch-ordinal", "Conflicting ordinal"),
        ("contradictory-dispatch-phase", "Conflicting phase"),
    ):
        record = order["order_results"][name]
        order_rows.append({
            "label": label,
            "confirmed_attempts": record["confirmed_attempts"],
            "score_present": record["score_present"],
            "issue": record["issue"]["kind"],
        })
    mixed = order["mixed"]
    order_rows.append({
        "label": "Omissions + invalid allocation",
        "confirmed_attempts": mixed["coverage"]["confirmed_attempts"],
        "score_present": mixed["score_present"],
        "transport_only_attempts": len(mixed["coverage"]["issues"]),
        "allocation": mixed["submitted_ledger"]["status"],
    })
    return {
        "scope": "development_fixture_observation",
        "sources": [fixed_pin, order_pin],
        "source_rows": source_rows,
        "observer_bytes_equal": fixed["observer_bytes_equal"],
        "order_rows": order_rows,
        "old_reversal_report_present": order["old_reversal_report_present"],
        "new_reversal_report_present": order["new_reversal_report_present"],
    }


def render(data, output):
    plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": INK})
    figure = plt.figure(figsize=(12.2, 4.5), facecolor="white")
    figure.text(0.055, 0.872, "H1 | Transport records and source judgments", size=20, weight="bold")
    figure.text(0.055, 0.807, "Public synthetic development controls", size=11, color=MUTED)

    figure.text(0.055, 0.682, "A  Same transport, different source decision", size=12, weight="bold")
    source = data["source_rows"]
    for index, row in enumerate(source):
        y = 0.55 - index * 0.13
        figure.text(0.055, y, row["label"], size=11)
        figure.text(0.43, y, f"{row['exact']}/{row['assigned_in_cell']} exact", size=11,
                    ha="right", weight="bold", color=(ACCEPTED, WITHHELD)[index])
    figure.text(0.055, 0.287, "Same signed observer bytes in both records", size=10, color=MUTED)
    figure.text(0.055, 0.221, f"{source[0]['confirmed_attempts']} confirmed attempts · "
                f"{source[0]['candidate_contacts']} charged candidate contacts each", size=10, color=MUTED)

    figure.text(0.49, 0.682, "B  Dispatch integrity controls", size=12, weight="bold")
    figure.text(0.84, 0.59, "Attempts", size=9, ha="right", color=MUTED)
    figure.text(0.95, 0.59, "Score", size=9, ha="right", color=MUTED)
    for index, row in enumerate(data["order_rows"]):
        y = 0.51 - index * 0.083
        score = "Emitted" if row["score_present"] else "Withheld"
        figure.text(0.49, y, row["label"], size=10)
        figure.text(0.84, y, str(row["confirmed_attempts"]), size=10, ha="right")
        figure.text(0.95, y, score, size=10, ha="right", color=WITHHELD)

    figure.text(0.055, 0.093, "Attempts cover the observed streams. Source accuracy is for one supplied 12-root cell.",
                size=9, color=MUTED)
    figure.savefig(output, dpi=170, metadata={"Description": "H1 public synthetic development controls"})
    plt.close(figure)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--root", type=Path, default=Path.cwd())
    args = parser.parse_args()
    data = build_data(args.root)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    render(data, args.output)
    data["image_sha256"] = hashlib.sha256(args.output.read_bytes()).hexdigest()
    data["matplotlib_version"] = matplotlib.__version__
    args.output.with_suffix(".json").write_text(json.dumps(data, indent=2) + "\n")


if __name__ == "__main__":
    main()

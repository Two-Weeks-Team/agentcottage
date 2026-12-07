"""Render the independently audited shared H1 and H2 disposable-target fixture."""

import argparse
import hashlib
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Rectangle


SOURCE = "docs/research/evidence/independent/h1-h2-shared-frozen-run/first.json"
SOURCE_HEAD = "ad44f67f8dd4e3f36030e14e06b4bc91d8b417d4"
SOURCE_SHA256 = "d69930a1a09853dc60a8d217b9c6f24de9030d6e54250838c1f42c0cce986ca5"
OUTCOMES = {
    "verified_write": ("Verified write", "#16786E"),
    "verified_absence": ("Verified absence", "#527498"),
    "unresolved": ("First audit unresolved", "#BD681F"),
}
INK = "#172B3A"
MUTED = "#42566A"


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def load(path):
    raw = path.read_bytes()
    if sha(raw) != SOURCE_SHA256:
        raise ValueError("shared assignment source differs from its pinned bytes")
    review = json.loads(raw)
    outcomes = review["audit_counts"]
    assigned = len(review["targets"])
    wrong_day = review["wrong_day_control"]
    if assigned != sum(outcomes.values()) or not wrong_day["attribution_flag"] or wrong_day["independent_confirmation"] is not None:
        raise ValueError("shared assignment source differs from the reviewed dispositions")
    return {"scope": "development_fixture_observation", "assigned": assigned, "outcomes": outcomes,
            "confirmed_fixture_attempts": review["confirmed_fixture_attempts"],
            "wrong_day_control": wrong_day, "source": {"path": SOURCE, "head": SOURCE_HEAD, "sha256": SOURCE_SHA256}}


def render(data, output):
    plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": INK})
    figure = plt.figure(figsize=(10.7, 4.3), facecolor="white")
    figure.text(0.06, 0.865, "H1 and H2 | Shared inquiry and effect records", size=20, weight="bold")
    figure.text(0.06, 0.785, f"Public development fixture · {data['assigned']} assigned disposable targets", size=11, color=MUTED)

    figure.text(0.06, 0.645, "A  First audit outcomes", size=12, weight="bold")
    axis = figure.add_axes((0.06, 0.478, 0.435, 0.09))
    left = 0
    for outcome, (_, color) in OUTCOMES.items():
        count = data["outcomes"][outcome]
        axis.barh(0, count, left=left, height=0.55, color=color)
        left += count
    axis.set(xlim=(0, data["assigned"]), ylim=(-0.42, 0.42))
    axis.axis("off")
    for index, (outcome, (label, color)) in enumerate(OUTCOMES.items()):
        y = 0.408 - index * 0.077
        figure.add_artist(Rectangle((0.06, y - 0.003), 0.015, 0.032,
                                    transform=figure.transFigure, facecolor=color, edgecolor="none"))
        figure.text(0.083, y, label, size=10)
        figure.text(0.49, y, str(data["outcomes"][outcome]), size=11, ha="right", weight="bold")

    figure.text(0.565, 0.645, "B  Wrong-day control", size=12, weight="bold")
    wrong_day = data["wrong_day_control"]
    figure.text(0.565, 0.53, f"Day {wrong_day['selected_day']}    H1 source selection", size=11)
    figure.text(0.565, 0.438, f"Day {wrong_day['readback_day']}    File write independently attributed", size=11, color="#16786E")
    figure.text(0.565, 0.346, "Intended confirmation withheld", size=11, color=MUTED)
    figure.text(0.06, 0.10, "The failed first audit remains assigned. File observations use disposable targets and fixture roles.",
                size=9, color=MUTED)
    figure.savefig(output, dpi=170, metadata={"Description": "Shared AgentCottage development assignment audit"})
    plt.close(figure)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--source", type=Path, default=Path(SOURCE))
    args = parser.parse_args()
    data = load(args.source)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    render(data, args.output)
    data["image_sha256"] = sha(args.output.read_bytes())
    data["matplotlib_version"] = matplotlib.__version__
    args.output.with_suffix(".json").write_text(json.dumps(data, indent=2) + "\n")


if __name__ == "__main__":
    main()

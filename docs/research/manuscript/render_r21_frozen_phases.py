"""Render signed frozen R2.1 phase replay counts and unresolved source scope."""

import argparse
import hashlib
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Patch


SOURCE = "docs/research/evidence/independent/r21-frozen-phase-replay/first.json"
SOURCE_HEAD = "427a2ffb5b02b9a9a71b48bf1573e531f4a6c10a"
SOURCE_SHA256 = "c53efbac3bfef0756b20b67bcb1687da1b5c6a01a03706d852ee35240b65390c"
CONDITIONS = {
    "matching-registry": "Current coverage",
    "stale-registry": "Stale coverage",
    "unrecorded-registry": "Unrecorded reply*",
}
ARMS = {"frozen_r21": "Selective inquiry", "schedule_broadcast": "Schedule broadcast"}
COLORS = {"frozen_r21": "#16786E", "schedule_broadcast": "#527498"}
INK = "#172B3A"
MUTED = "#42566A"


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def load(source):
    raw = source.read_bytes()
    if sha(raw) != SOURCE_SHA256:
        raise ValueError("signed frozen phase source differs from its pinned bytes")
    replay = json.loads(raw)
    rows = []
    for condition, label in CONDITIONS.items():
        control = replay["controls"][condition]
        observed = {item["arm"]: item for item in control["frozen_processes"]}
        for arm in ARMS:
            result = observed[arm]
            rows.append({
                "condition": condition, "label": label, "arm": arm,
                "contacts": len(result["addressed_endpoints"]),
                "child_phases": [item["phase"] for item in result["raw_phase_replay"]],
                "terminal_source": result["terminal_source"],
            })
    return {"scope": "development_fixture_observation", "rows": rows,
            "raw_phases_replayed": replay["raw_phases_replayed"],
            "source": {"path": SOURCE, "head": SOURCE_HEAD, "sha256": SOURCE_SHA256}}


def render(data, output):
    plt.rcParams.update({"font.family": "DejaVu Sans", "text.color": INK})
    figure = plt.figure(figsize=(10.5, 4.65), facecolor="white")
    figure.text(0.065, 0.88, "Frozen R2.1 | Contacts and child process phases", size=20, weight="bold")
    figure.text(0.065, 0.803, f"Public development fixture · One three-route root per condition · "
                f"{data['raw_phases_replayed']} byte-matched child replays", size=10.5, color=MUTED)
    rows = {(row["condition"], row["arm"]): row for row in data["rows"]}
    for index, title in enumerate(("Addressed contacts", "Observed child phases")):
        axis = figure.add_axes((0.255 + index * 0.38, 0.235, 0.315, 0.415))
        axis.set_title(title, fontsize=12, loc="left", pad=13, color=INK, weight="bold")
        for position, (condition, _) in enumerate(CONDITIONS.items()):
            for arm, offset in zip(ARMS, (-0.17, 0.17), strict=True):
                row = rows[condition, arm]
                value = row["contacts"] if index == 0 else len(row["child_phases"])
                axis.barh(position + offset, value, color=COLORS[arm], height=0.27)
                axis.text(value + 0.10, position + offset, str(value), va="center", fontsize=9, weight="bold")
        axis.set(xlim=(0, 4.55), ylim=(2.52, -0.52), xticks=range(5), yticks=range(3))
        axis.set_yticklabels(CONDITIONS.values() if index == 0 else [], fontsize=10)
        axis.tick_params(axis="both", length=0, pad=8, labelcolor=MUTED)
        axis.spines[:].set_visible(False)
        axis.set_axisbelow(True)
        axis.xaxis.grid(True, color="#E0E7EE", lw=0.75)
    legend = [Patch(color=COLORS[arm], label=label) for arm, label in ARMS.items()]
    figure.legend(handles=legend, bbox_to_anchor=(0.055, 0.185), loc="upper left", frameon=False,
                  ncol=2, fontsize=10, labelcolor=MUTED)
    figure.text(0.065, 0.060, "* Selective inquiry stopped after its paid registry attempt. The directory phase produced an intermediate plan.",
                fontsize=9, color=MUTED)
    figure.savefig(output, dpi=170, metadata={"Description": "Frozen R2.1 synthetic development phase replay"})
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

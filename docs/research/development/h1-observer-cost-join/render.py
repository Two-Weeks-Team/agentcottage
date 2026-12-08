"""Plot confirmed charge counts and admission on the disclosed fixture."""

import argparse
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")

import matplotlib.pyplot as plt


def render(path, output):
    cases = json.loads(path.read_bytes())["cases"]
    labels = (
        ("recorded_capture", "Recorded signed capture"),
        ("both_relabel_nonce", "Two views relabel one attempt"),
        ("both_omit_registry", "Two views omit both registry contacts"),
        ("trusted_recorded_pin_with_alternate_stream", "Alternate capture under recorded pin"),
        ("alternative_empty_under_own_pin", "Alternate capture under separate pin"),
    )
    plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 11})
    fig, ax = plt.subplots(figsize=(11.0, 4.2), dpi=170)
    fig.subplots_adjust(left=0.38, right=0.97, top=0.76, bottom=0.22)
    fig.suptitle("An unchanged total can conceal a substituted contact",
                 x=0.08, y=0.93, ha="left", fontweight="bold", fontsize=17)
    fig.text(0.08, 0.83, "Disclosed synthetic observer fixture · four surrogate arm labels", color="#38475a")
    for index, (name, _) in enumerate(labels):
        case = cases[name]
        count = case["confirmed_attempts"]
        accepted = case["candidate"] is not None
        ink = "#2c567e" if accepted else "#a84829"
        if count is not None:
            ax.barh(index, count, height=0.46, color=ink, alpha=0.85)
            ax.text(count + 1.1, index, str(count), va="center", color=ink)
        comparison = ("Capture unverified" if count is None else
                      f'{case["candidate"]} vs {case["broadcast"]}' if accepted else "Comparison withheld")
        ax.text(103, index, comparison, va="center", color=ink, fontsize=10)
    ax.set_yticks(range(len(labels)), [label for _, label in labels])
    ax.invert_yaxis()
    ax.set_xlim(0, 145)
    ax.set_xticks([0, 24, 48, 72, 96])
    ax.set_xlabel("Confirmed fixture contacts across the four arm labels", loc="left")
    ax.set_axisbelow(True)
    ax.grid(axis="x", alpha=0.25)
    ax.tick_params(axis="y", length=0, pad=10)
    ax.spines[["top", "right", "left"]].set_visible(False)
    fig.text(0.38, 0.064, "Right column shows candidate vs broadcast when admitted.",
             fontsize=9, color="#38475a")
    fig.savefig(output, metadata={"Software": "AgentCottage development evidence"})
    plt.close(fig)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    render(args.report, args.output)

import json
from pathlib import Path
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


source, output = map(Path, sys.argv[1:])
observation = json.loads(source.read_bytes())


def seconds(field):
    return [value / 1_000_000_000 for value in observation[field]]


origin = seconds("origin_bracket_relative_to_receiver_integer_second_ns")
receiver = seconds("receiver_quantization_cell_relative_ns")
offset = seconds("clock_offset_interval_ns")

fig, (upper, lower) = plt.subplots(2, 1, figsize=(9.2, 4.8), layout="constrained")
fig.suptitle("M2 clock offset from one paired setup observation", fontsize=16, weight="bold")

for axis in (upper, lower):
    axis.spines[["top", "left", "right"]].set_visible(False)
    axis.axvline(0, color="#8e9ca7", linestyle="--", linewidth=1)

upper.set(yticks=[0, 1], yticklabels=["Receiver quantization", "Origin observation bracket"],
          xlim=(-1.2, 1.25), ylim=(-0.5, 1.55), xlabel="Seconds relative to the receiver's recorded integer second")
upper.hlines(1, *origin, color="#195b72", linewidth=6)
upper.plot(origin, [1, 1], "o", color="#195b72")
upper.hlines(0, *receiver, color="#6f6b83", linewidth=6)
upper.plot(receiver[0], 0, "o", color="#6f6b83")
upper.plot(receiver[1], 0, "o", color="#6f6b83", markerfacecolor="white")
for value in origin:
    upper.text(value, 1.16, f"{value:+.6f}", ha="center", fontsize=9)

lower.set(yticks=[], xlim=(-0.8, 2.25), ylim=(-0.42, 0.92),
          xlabel="Mac mini clock minus origin clock, in seconds")
lower.hlines(0.42, *offset, color="#1d715f", linewidth=8)
lower.plot(offset, [0.42, 0.42], "o", color="#1d715f")
for value in offset:
    lower.text(value, 0.61, f"{value:+.6f} s", ha="center", fontsize=10)
lower.text(0.5, 0.14, "Conservative interval derived from the recorded timestamps",
           transform=lower.transAxes, ha="center", fontsize=9, color="#34485c",
           bbox={"facecolor": "white", "edgecolor": "none", "pad": 1})

fig.savefig(output, dpi=150, facecolor="white")

"""Forward generator and trace format for a disclosed deterministic deck."""

from struct import Struct


HEADER = Struct(">5sBB")
DRAW = Struct(">HB")
MAGIC = b"ACH3D"
SCENARIOS = ("boundary", "alternative")


def limit(contract, blocks, scenario):
    if scenario == 0:
        return contract["boundary_successes"]
    choices = contract["joint_successes"]
    return choices.get(str(blocks), choices["other"])


def deck(contract, blocks, scenario):
    size = contract["assigned_trials_per_cell"]
    offset = 101 * blocks + 503 * scenario
    cutoff = limit(contract, blocks, scenario)
    yield HEADER.pack(MAGIC, blocks, scenario)
    for ordinal in range(size):
        mask = 63 if (37 * ordinal + offset) % size < cutoff else 0
        yield DRAW.pack(ordinal, mask)


def observed_histogram(records):
    """Reproduce the old aggregate boundary for the indistinguishability controls."""
    counts = [0] * 64
    for _, mask in DRAW.iter_unpack(records[HEADER.size:]):
        counts[mask] += 1
    return counts

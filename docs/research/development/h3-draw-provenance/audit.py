"""Ordered draw intake for the disclosed development model."""

from deck import DRAW, HEADER, MAGIC, limit


def audit_cell(contract, blocks, scenario, data):
    if data is None:
        return None
    if data[:HEADER.size] != HEADER.pack(MAGIC, blocks, scenario):
        raise ValueError("cell header disagrees with the frozen assignment")
    records = memoryview(data)[HEADER.size:]
    trials, remainder = divmod(len(records), DRAW.size)
    if remainder:
        raise ValueError("partial draw record")
    horizon = contract["assigned_trials_per_cell"]
    if trials > horizon:
        raise ValueError("capture exceeds the fixed horizon")

    inverse = pow(37, -1, horizon)
    offset = 101 * blocks + 503 * scenario
    success_slots = {inverse * (rank - offset) % horizon for rank in range(limit(contract, blocks, scenario))}
    counts = [0] * 64
    for index, (ordinal, mask) in enumerate(DRAW.iter_unpack(records)):
        if ordinal != index:
            raise ValueError(f"draw ordinal {ordinal} disagrees with assigned slot {index}")
        if mask != (63 if index in success_slots else 0):
            raise ValueError(f"draw mask disagrees with frozen deck at slot {index}")
        counts[mask] += 1
    return counts

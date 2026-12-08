"""Classify direct-registry arrivals in the disclosed timing fixture."""


def arrival_disposition(elapsed, cutoff):
    if type(elapsed) is not int or elapsed < 0 or type(cutoff) is not int or cutoff <= 0:
        raise ValueError("expected a nonnegative integer arrival and positive integer cutoff")
    return "delivered" if elapsed < cutoff else "timeout"


def timeout_mask(arrivals, cutoff):
    return sum(1 << index for index, elapsed in enumerate(arrivals) if arrival_disposition(elapsed, cutoff) == "timeout")

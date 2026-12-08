"""Classify direct-registry arrivals in the disclosed timing fixture."""


def arrival_disposition(elapsed, cutoff):
    """Red baseline that treats the cutoff as an admissible arrival time."""
    return "delivered" if elapsed <= cutoff else "timeout"

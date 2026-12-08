"""Audit correspondence of native refusal occurrences in the disclosed fixture."""


def native_correspondence(requests, denials):
    """Red baseline that equates distinct refusal bytes with a unique pairing."""
    unique = len({denial["artifact"] for denial in denials})
    return {"compatible_bijections": 1 if unique == len(requests) else 2}

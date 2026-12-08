"""Ordered draw intake for the disclosed development model."""

from deck import observed_histogram


def audit_cell(contract, blocks, scenario, data):
    return None if data is None else observed_histogram(data)

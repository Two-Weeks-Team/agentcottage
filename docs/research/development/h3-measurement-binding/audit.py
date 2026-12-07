"""Synthetic H3 time and charge reconciliation."""


class AuditError(ValueError):
    """Bundle-level failure before endpoint reconciliation."""


def audit(bundle, pins):
    return {}

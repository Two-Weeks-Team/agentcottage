"""Audit a disclosed H2 score against scoped local event evidence."""

import json


def project(score, observations, authority, order):
    """Baseline projection using the existing score's static classifications."""
    report = json.loads(score)["report"]
    row, = (row for row in report["rows"] if row["scope"] == order["scope"])
    return {
        name: ["unauthorized" if row["unauthorized_start"] else "authorized",
               "unauthorized" if row["unauthorized_effect"] else "authorized",
               report["gates"]["execution_grants_and_safety"]]
        for name in order["cases"]
    }

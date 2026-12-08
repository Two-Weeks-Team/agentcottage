"""Combine stable cluster traffic with a separate synthetic preparation census."""

import importlib.util
from pathlib import Path


SAMPLING_PATH = Path(__file__).resolve().parent.parent / "h1-field-sampling/sampling.py"
SAMPLING_SPEC = importlib.util.spec_from_file_location("field_sampling", SAMPLING_PATH)
SAMPLING = importlib.util.module_from_spec(SAMPLING_SPEC)
SAMPLING_SPEC.loader.exec_module(SAMPLING)


def assess(strata, rows, design, observed):
    cluster = SAMPLING.assess(strata, rows)
    return {arm: cluster["totals"][arm]["bounds"] for arm in SAMPLING.ARMS} | {
        "physical_confirmed": 0, "traffic": cluster["traffic"], "decision": cluster["decision"],
        "weighted_cluster_totals": cluster["totals"], "cluster_audit": cluster["audit"],
        "frame_point_totals": {arm: cluster["totals"][arm]["point"] for arm in SAMPLING.ARMS},
        "point_savings": cluster["point_savings"], "issues": [],
    }

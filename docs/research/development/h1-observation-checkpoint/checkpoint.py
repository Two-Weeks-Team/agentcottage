"""First Red scores a valid disclosed capture without a checkpoint check."""

import importlib.util
from pathlib import Path


JOIN_PATH = Path(__file__).resolve().parents[1] / "h1-observer-cost-join/join.py"
JOIN_SPEC = importlib.util.spec_from_file_location("observer_cost_join", JOIN_PATH)
JOIN = importlib.util.module_from_spec(JOIN_SPEC)
JOIN_SPEC.loader.exec_module(JOIN)


def assess(scope, first, first_pin, current, current_pin, presented, capture, bundle, views, safety):
    observed = JOIN.assess(capture, bundle, views, safety)
    return {
        "admission": "admitted", "published": presented, "confirmed": observed["confirmed_attempts"],
        "current_candidate": observed["candidate"], "first_candidate": observed["candidate"],
        "decision": observed["decision"], "issues": observed["issues"], "first_replay": observed,
        "source": observed["source"], "grant": observed["grant"],
    }

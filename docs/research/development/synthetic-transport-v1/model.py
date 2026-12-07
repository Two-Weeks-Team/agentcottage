"""Development-only delivery and trust sensitivity model."""

import json
import sys
from copy import deepcopy
from fractions import Fraction
from pathlib import Path


ROOT = Path(__file__).parent
# Reuse the neighboring frozen development model without editing its files.
sys.path.insert(0, str(ROOT.parent / "synthetic-v1"))
from fixture_data import frozen, receipt, routing_cases  # noqa: E402
from routing import evaluate  # noqa: E402


def _units(trace):
    return len(trace["schedule_attempts"]) + len(trace["advisory_attempts"]) + trace["registry_attempts"]


def _profile(cases, spec, threshold):
    paid_roots = set(spec["paid_roots"])
    closure_roots = {case["id"].rsplit("/", 1)[1] for kind, case in cases if kind == "closure"}
    if not paid_roots <= closure_roots or (paid_roots and not spec["carrier"]):
        raise ValueError("a paid carrier profile requires enabled proof delivery on closure roots")
    rows = []
    for _, case in cases:
        name = case["id"].rsplit("/", 1)[1]
        direct = {**case, "proof": case["proof"] if spec["direct"] else None}
        carrier = {**case, "proof": case["proof"] if spec["carrier"] else None}
        broadcast = evaluate(case, "broadcast")
        registry = evaluate(direct, "registry_first_model")
        candidate = evaluate(carrier, "candidate")
        upstream = int(name in paid_roots and case["routes"][0]["id"] in candidate["schedule_attempts"])
        rows.append({"case_id": case["id"], "upstream": upstream,
                     "broadcast": broadcast, "registry_first": registry, "candidate": candidate})
    budget = sum(_units(row["broadcast"]) for row in rows)
    registry_cost = sum(_units(row["registry_first"]) for row in rows)
    extra = sum(row["upstream"] for row in rows)
    candidate_cost = sum(_units(row["candidate"]) for row in rows) + extra
    exact = sum(row["candidate"]["source"] == row["broadcast"]["source"] for row in rows)
    reduction = Fraction(budget - candidate_cost, budget)
    comparison = "tie"
    if candidate_cost < registry_cost:
        comparison = "better"
    elif candidate_cost > registry_cost:
        comparison = "worse"
    return {"broadcast": budget, "registry_first": registry_cost, "candidate_total": candidate_cost,
            "candidate_upstream": extra, "candidate_source_exact": exact,
            "gate": "pass" if reduction >= threshold and exact == len(rows) else "fail",
            "candidate_vs_registry_first": comparison, "cases": rows}


def _late_contradiction(case, revised):
    shifted = deepcopy(case)
    shifted["routes"][-1]["receipt"] = revised
    return {
        "case_id": shifted["id"], "assumption": "authenticated_but_dishonest_issuer",
        "expected_source": "select:" + revised["day"], "first_peer": shifted["routes"][0]["id"],
        "later_peer": shifted["routes"][-1]["id"],
        **{arm: evaluate(shifted, arm) for arm in ("candidate", "broadcast", "registry_first_model")},
    }


def study(config):
    inputs = frozen("inputs")["routing"]
    cases = dict(routing_cases(inputs))["complete"]
    threshold = Fraction(*inputs["broadcast_threshold_fraction"])
    contradictions = set(config["dishonest_proof_roots"])
    revised = receipt(inputs, "newer")
    return {
        "scope": "synthetic_transport_sensitivity_only",
        "base_fixture_head": config["base_fixture_head"],
        "profiles": {profile["id"]: _profile(cases, profile, threshold) for profile in config["profiles"]},
        "dishonest_proof": [_late_contradiction(case, revised) for kind, case in cases
                            if kind == "closure" and case["id"].rsplit("/", 1)[1] in contradictions],
    }


if __name__ == "__main__":
    print(json.dumps(study(json.loads((ROOT / "inputs.json").read_text())), sort_keys=True, indent=2))

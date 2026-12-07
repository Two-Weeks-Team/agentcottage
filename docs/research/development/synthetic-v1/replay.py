"""Emit the first or replayed outcomes for the frozen synthetic contract."""

import json
from copy import deepcopy
from fractions import Fraction
from pathlib import Path
from tempfile import TemporaryDirectory

import accounting
import m2
from fixture_data import (
    advisory_cases, effect_cases, false_closure_cases, frozen, grant_cases, receipt,
    routing_cases, source_permutations, staffing_cases,
)
from routing import ARMS, evaluate


FREEZE_HEAD = "6bce467b0b95d60188b2ecfb3c331e67f2f985ad"
BUDGET_ARMS = ("candidate", "broadcast", "registry_first_model")


def _trace(case, arms):
    return {"case_id": case["id"], "arms": {arm: evaluate(case, arm) for arm in arms}}


def _cost(trace, unit):
    return unit * (len(trace["schedule_attempts"]) + len(trace["advisory_attempts"]) + trace["registry_attempts"])


def _budget(inputs, oracle, cases_by_state):
    reports = {}
    for state, cases in cases_by_state.items():
        rows = [{"expected_source": oracle["budget_sources"][kind], **_trace(case, BUDGET_ARMS)}
                for kind, case in cases]
        totals = {arm: sum(_cost(row["arms"][arm], inputs["unit_cost"]) for row in rows) for arm in BUDGET_ARMS}
        exact = sum(row["arms"]["candidate"]["source"] == row["expected_source"] for row in rows)
        losses = sum(row["arms"]["broadcast"]["source"] == row["expected_source"]
                     and row["arms"]["candidate"]["source"] != row["expected_source"] for row in rows)
        baseline = totals["broadcast"]
        saving = Fraction(baseline - totals["candidate"], baseline) if baseline else None
        threshold = Fraction(*inputs["broadcast_threshold_fraction"])
        if saving is None:
            decision = "inconclusive"
        else:
            decision = "pass" if saving >= threshold and exact == len(rows) and not losses else "fail"
        reports[state] = {"totals": totals, "candidate_exact": exact, "candidate_source_losses": losses,
                          "denominator": len(rows), "saving": None if saving is None else str(saving),
                          "conditional_h1": decision, "rows": rows}
    return reports


def _omission_witnesses(inputs, cases):
    rows = []
    for kind, case in cases:
        if kind != "closure":
            continue
        first = evaluate(case, "candidate")["source"]
        for position, route in enumerate(case["routes"]):
            other = deepcopy(case)
            other["routes"][position]["receipt"] = receipt(inputs, "newer")
            rows.append({"case_id": case["id"], "omitted_route": route["id"],
                         "visible_receipts": [item["receipt"] for item in case["routes"] if item["id"] != route["id"]],
                         "alternative_hidden_receipt": other["routes"][position]["receipt"],
                         "full_decisions": [first, evaluate(other, "candidate")["source"]]})
    return rows


def _compare_errors(rows, field, left, right, expected):
    return {arm: sum(row["arms"][arm][field] != row[expected] for row in rows) for arm in (left, right)}


def _routing(inputs, oracle):
    cases = dict(routing_cases(inputs))
    budget = _budget(inputs, oracle, cases)
    false_closure = [{"proof_state": state, **_trace(case, BUDGET_ARMS)}
                     for state, case in false_closure_cases(inputs)]
    advisory = [{"access": access, **_trace(case, BUDGET_ARMS)} for access, case in advisory_cases(inputs)]
    source = [{"order": list(order), "expected_source": oracle["versioned"], **_trace(case, ("broadcast", "unversioned"))}
              for order, case in source_permutations(inputs)]
    observation = [{
        "observer": observer, "claim_day": claim_day, "effect_state": effect,
        "expected_confirmation": oracle["confirmation"][observer] if effect == "written" else None,
        **_trace(case, ("broadcast", "executor_claim")),
    } for observer, claim_day, effect, case in effect_cases(inputs)]
    grants = [{"expected_grant": grant, **_trace(case, ARMS)} for grant, case in grant_cases(inputs)]
    return {
        "budget": budget, "false_closure": false_closure, "advisory": advisory,
        "no_proof_omission_witnesses": _omission_witnesses(inputs, cases["unavailable"]),
        "source": source, "source_errors": _compare_errors(source, "source", "broadcast", "unversioned", "expected_source"),
        "observation": observation,
        "observation_errors": _compare_errors(observation, "confirmation", "broadcast", "executor_claim", "expected_confirmation"),
        "grants": grants,
    }


def report():
    inputs, oracle = frozen("inputs"), frozen("oracle")
    m2_results = {}
    for scenario in inputs["m2"]["cases"]:
        with TemporaryDirectory(prefix="agentcottage-synthetic-m2-") as directory:
            m2_results[scenario] = m2.run_case(scenario, inputs["m2"], Path(directory))
    return {
        "scope": "development_only_synthetic_fixtures", "fixture_freeze_head": FREEZE_HEAD,
        "routing": _routing(inputs["routing"], oracle["routing"]), "m2": m2_results,
        "h3": {name: {"inputs": scenario, "results": accounting.compare(scenario)}
               for name, scenario in staffing_cases(inputs["h3"])},
    }


if __name__ == "__main__":
    print(json.dumps(report(), sort_keys=True, indent=2))

from copy import deepcopy
from fractions import Fraction
from unittest import TestCase

from fixture_data import false_closure_cases, frozen, receipt, routing_cases
from routing import evaluate


INPUTS = frozen("inputs")["routing"]
ORACLE = frozen("oracle")["routing"]


def units(trace):
    return (len(trace["schedule_attempts"]) + len(trace["advisory_attempts"])
            + trace["registry_attempts"]) * INPUTS["unit_cost"]


class RoutingBudgetTests(TestCase):
    def test_fixed_routes_keep_fidelity_under_each_proof_availability(self):
        for availability, cases in routing_cases(INPUTS):
            with self.subTest(availability=availability):
                row = ORACLE["budget"][availability]
                results = {
                    arm: [evaluate(case, arm) for _, case in cases]
                    for arm in ("broadcast", "registry_first_model", "candidate")
                }
                for arm, traces in results.items():
                    self.assertEqual(sum(map(units, traces)), row[arm], arm)
                    for (kind, _), trace in zip(cases, traces, strict=True):
                        self.assertEqual(trace["source"], ORACLE["budget_sources"][kind])
                        contacted = trace["schedule_attempts"] + trace["advisory_attempts"]
                        self.assertCountEqual(contacted, set(contacted))
                threshold_n, threshold_d = INPUTS["broadcast_threshold_fraction"]
                baseline, candidate = (sum(map(units, results[arm])) for arm in ("broadcast", "candidate"))
                exact = sum(trace["source"] == ORACLE["budget_sources"][kind]
                            for (kind, _), trace in zip(cases, results["candidate"], strict=True))
                meets_budget = threshold_d * (baseline - candidate) >= threshold_n * baseline
                self.assertEqual(exact, row["exact"])
                self.assertEqual("pass" if meets_budget and exact == len(cases) else "fail", row["conditional_h1"])

    def test_bad_or_missing_coverage_never_hides_the_new_governing_day(self):
        for proof_kind, case in false_closure_cases(INPUTS):
            with self.subTest(proof_kind=proof_kind):
                trace = evaluate(case, "candidate")
                expected = ORACLE["false_closure"]
                self.assertEqual(trace["source"], expected["source"])
                self.assertEqual(len(trace["schedule_attempts"]), expected["schedule_attempts"])
                self.assertEqual(trace["registry_attempts"], expected["registry_attempts"])

    def test_each_omitted_governing_route_can_hide_a_different_source_decision(self):
        unavailable = dict(routing_cases(INPUTS))["unavailable"]
        witness_count = 0
        for kind, case in unavailable:
            if kind != "closure":
                continue
            full = evaluate(case, "candidate")
            for position, hidden in enumerate(case["routes"]):
                with self.subTest(case=case["id"], route=hidden["id"]):
                    alternate = deepcopy(case)
                    alternate["routes"][position]["receipt"] = receipt(INPUTS, "newer")
                    visible_a = [route for route in case["routes"] if route["id"] != hidden["id"]]
                    visible_b = [route for route in alternate["routes"] if route["id"] != hidden["id"]]
                    self.assertEqual(visible_a, visible_b)
                    self.assertEqual(full["source"], ORACLE["budget_sources"]["closure"])
                    self.assertEqual(evaluate(alternate, "candidate")["source"], ORACLE["false_closure"]["source"])
                    self.assertIn(hidden["id"], full["schedule_attempts"])
                    witness_count += 1
        bound = ORACLE["no_proof_bound"]
        self.assertEqual(witness_count, bound["possible_omission_witnesses"])
        self.assertEqual(witness_count, bound["safe_closure_attempts"])
        total = sum(units(evaluate(case, "broadcast")) for _, case in unavailable)
        self.assertEqual(total, bound["safe_total_attempts"])
        self.assertEqual(Fraction(total - bound["safe_total_attempts"], total), Fraction(*bound["upper_savings_fraction"]))

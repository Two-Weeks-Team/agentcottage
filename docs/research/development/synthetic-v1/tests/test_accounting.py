from unittest import TestCase

from accounting import compare
from fixture_data import frozen, staffing_cases


INPUTS = frozen("inputs")["h3"]
ORACLE = frozen("oracle")["h3"]


class AccountingTests(TestCase):
    def test_all_staffing_scenarios_keep_assigned_work_and_report_separate_dispositions(self):
        for name, scenario in staffing_cases(INPUTS):
            with self.subTest(scenario=name):
                result = compare(scenario)
                self.assertEqual(result.get("scope"), ORACLE["scope"])
                expected = ORACLE["staffed"][name]
                self.assertEqual(result.get("decision"), expected["decision"])
                staff = result["arms"]["staffed"]
                self.assertEqual(staff, {key: value for key, value in expected.items() if key != "decision"})
                self.assertEqual({row["quality"][1] for row in result["arms"].values()}, {ORACLE["assigned_per_arm"]})

    def test_six_contrasts_apply_cost_quality_and_minute_bounds_to_each_control(self):
        for name in ("favorable", "missing_data"):
            with self.subTest(scenario=name):
                result = compare(dict(staffing_cases(INPUTS))[name])
                contrasts = result.get("contrasts", [])
                self.assertEqual([(row["control"], row["metric"]) for row in contrasts],
                                 [(arm, metric) for arm in INPUTS["arms"][1:] for metric in ("minutes", "cost", "quality")])
                expected = ORACLE["favorable_component_decisions" if name == "favorable" else "missing_component_decisions"]
                self.assertEqual([row["decision"] for row in contrasts], expected)
                if name == "favorable":
                    for arm, totals in ORACLE["favorable_control_totals"].items():
                        self.assertEqual(result["arms"][arm], totals)

    def test_stop_keeps_the_unfinished_cases_and_overrides_positive_endpoint_arithmetic(self):
        result = compare(dict(staffing_cases(INPUTS))["safety"])
        self.assertEqual(result.get("decision"), "safety_failure")
        self.assertEqual(result["incidents"], ["authority"])
        self.assertEqual(result["arms"]["staffed"]["quality"], [18, 20])
        self.assertEqual([row["decision"] for row in result["contrasts"]], ["pass"] * 6)

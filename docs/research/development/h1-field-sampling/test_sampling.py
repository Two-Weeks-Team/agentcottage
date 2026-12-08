import json
from fractions import Fraction
from itertools import combinations, product
from pathlib import Path
import sys
import unittest

from sampling import assess


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())


def stratum(name, population, sample, candidate=(0, 26), broadcast=(26, 26)):
    return {"id": name, "population_size": population, "sample": sample,
            "support": {"candidate": candidate, "broadcast": broadcast}}


def observed(candidate, broadcast=26, source="exact", grant="valid"):
    return {"candidate": [candidate, candidate], "broadcast": [broadcast, broadcast],
            "source": source, "grant": grant}


def literal_cases():
    near_census = [f"c{i}" for i in range(95)]
    informative = [f"i{i}" for i in range(250)]
    return {
        "census_equality": ([stratum("unit", 1, ["a"], (0, None), (0, None))], {"a": observed(7, 10)}),
        "strong_bounded_sample": ([stratum("large", 100, near_census, (16, 23))],
                                  {key: observed(16) for key in near_census}),
        "informative_sample_bound": ([stratum("medium", 1000, informative)],
                                     {key: observed(12) for key in informative}),
        "no_proof_census": ([stratum("fixed", 1, ["a"])], {"a": observed(26)}),
        "favorable_point_known_uncertainty": ([stratum("sparse", 26, ["a"])], {"a": observed(18)}),
        "same_contacts_unknown_grant": ([stratum("fixed", 1, ["a"])], {"a": observed(18, grant="unknown")}),
        "safety_violation_even_at_exact_savings": ([stratum("fixed", 1, ["a"])], {"a": observed(18, grant="violation")}),
        "missing_assigned_row": ([stratum("fixed", 2, ["a", "b"])], {"a": observed(18), "b": None}),
        "unbounded_sampled_stratum": ([stratum("unbounded", 2, ["a"], (0, None))], {"a": observed(18)}),
        "zero_broadcast": ([stratum("zero", 1, ["a"], (0, 0), (0, 0))], {"a": observed(0, 0)}),
        "possible_zero_broadcast": ([stratum("unclear", 1, ["a"], (0, 0), (0, 26))], {"a": None}),
    }


def enumerate_samples():
    specification = ORACLE["enumeration"]
    first_size, second_size = specification["first_stratum_population"], specification["second_stratum_population"]
    frames, exact_samples, partial_samples = 0, 0, 0
    worst_lower, worst_upper, worst_partial_lower, worst_partial_upper = (Fraction(0),) * 4
    groups = list(combinations(range(first_size), 2))
    for outcome in product(specification["cluster_options"], repeat=first_size + second_size):
        frames += 1
        real_candidate, real_broadcast = [sum(row[index] for row in outcome) for index in range(2)]
        ratio = 1 - Fraction(real_candidate, real_broadcast)
        estimates = {arm: [] for arm in ("candidate", "broadcast")}
        missed_lower, missed_upper, partial_lower, partial_upper = 0, 0, 0, 0
        for group, second in product(groups, range(first_size, first_size + second_size)):
            rows = {str(index): observed(*outcome[index]) for index in (*group, second)}
            strata = [stratum("first", first_size, list(map(str, group)), (1, 4), (4, 6)),
                      stratum("second", second_size, [str(second)], (1, 4), (4, 6))]
            audit = assess(strata, rows)
            # Independently compute the inverse-inclusion weighted value over the
            # two frozen strata and compare its distribution to the aggregator.
            for index, arm in enumerate(estimates):
                sampled = (sum(outcome[i][index] for i in group) * Fraction(first_size, 2)
                           + second_size * outcome[second][index])
                assert Fraction(audit["totals"][arm]["point"]) == sampled
                estimates[arm].append(sampled)
            exact_samples += 1
            missed_lower += Fraction(audit["savings_lower"]) > ratio
            missed_upper += Fraction(audit["savings_upper"]) < ratio
            missing = assess(strata, {**rows, str(group[0]): None})
            assert missing["assigned_clusters"] == 3 and missing["audit"]["missing_rows"] == 1
            partial_samples += 1
            partial_lower += Fraction(missing["savings_lower"]) > ratio
            partial_upper += Fraction(missing["savings_upper"]) < ratio
        replicates = specification["selections_per_frame"]
        for arm, total in zip(estimates, (real_candidate, real_broadcast), strict=True):
            values = estimates[arm]
            assert sum(values) / len(values) == total
            variance = sum((value - total) ** 2 for value in values) / len(values)
            assert variance <= Fraction(audit["totals"][arm]["variance_upper"])
        worst_lower = max(worst_lower, Fraction(missed_lower, replicates))
        worst_upper = max(worst_upper, Fraction(missed_upper, replicates))
        worst_partial_lower = max(worst_partial_lower, Fraction(partial_lower, replicates))
        worst_partial_upper = max(worst_partial_upper, Fraction(partial_upper, replicates))
    return {"fixed_frames": frames, "samples": exact_samples, "missing_cost_projections": partial_samples,
            "worst_noncoverage_each_direction": [str(worst_lower), str(worst_upper)],
            "worst_missing_noncoverage_each_direction": [str(worst_partial_lower), str(worst_partial_upper)]}


class SamplingBoundary(unittest.TestCase):
    def test_complete_census_preserves_exact_gate(self):
        result = assess([stratum("unit", 1, ["a"], (0, None), (0, None))], {"a": observed(7, 10)})
        self.assertEqual(result["decision"], ORACLE["literal_decisions"]["census_equality"])

    def test_favorable_point_estimate_does_not_certify_sample(self):
        result = assess([stratum("sparse", 26, ["a"])], {"a": observed(18)})
        self.assertEqual(result["point_savings"], ORACLE["favorable_point_ratio"])
        self.assertEqual(result["decision"], ORACLE["literal_decisions"]["favorable_point_known_uncertainty"])

    def test_same_cost_with_unobserved_grant_is_inconclusive(self):
        result = assess([stratum("unit", 1, ["a"])], {"a": observed(18, grant="unknown")})
        self.assertEqual(result["decision"], ORACLE["literal_decisions"]["same_contacts_unknown_grant"])

    def test_literal_strata_report_expected_cost_and_gating(self):
        for label, inputs in literal_cases().items():
            with self.subTest(label=label):
                self.assertEqual(assess(*inputs)["decision"], ORACLE["literal_decisions"][label])

    def test_unequal_sampling_weights_apply_before_ratio(self):
        result = assess([stratum("small", 2, ["a"], (0, 10), (10, 10)),
                         stratum("large", 6, ["b"], (0, 10), (10, 10))],
                        {"a": observed(0, 10), "b": observed(10, 10)})
        self.assertEqual(result["point_savings"], ORACLE["weighted_point_ratio"])
        self.assertEqual(result["totals"]["candidate"]["variance_upper"], "1000")
        self.assertEqual(result["totals"]["broadcast"]["variance_upper"], "0")

    def test_missing_and_unknown_audits_stay_assigned(self):
        result = assess(*literal_cases()["missing_assigned_row"])
        self.assertEqual(result["assigned_clusters"], 2)
        self.assertEqual(result["totals"]["candidate"]["bounds"], [18, 44])
        self.assertEqual(result["audit"], {"missing_rows": 1, "source_losses": 0, "grant_violations": 0,
                                           "source_unresolved": 1, "grant_unresolved": 1})
        self.assertIsNone(result["point_savings"])

    def test_zero_and_unverified_broadcast_stay_distinct(self):
        known = assess(*literal_cases()["zero_broadcast"])
        possible = assess(*literal_cases()["possible_zero_broadcast"])
        self.assertEqual(known["traffic"], "zero_broadcast")
        self.assertEqual(possible["traffic"], "positive_broadcast_unverified")
        self.assertIsNone(known["savings_lower"])
        self.assertIsNone(possible["savings_upper"])

    def test_missing_ceiling_withholds_sample_inference_even_with_exact_selected_row(self):
        result = assess(*literal_cases()["unbounded_sampled_stratum"])
        self.assertEqual(result["totals"]["candidate"]["bounds"], [18, None])
        self.assertEqual(result["traffic"], "sample_support_unverified")
        self.assertIsNone(result["savings_lower"])
        self.assertIsNone(result["savings_upper"])

    def test_census_recovers_equality_without_synthetic_upper_ceiling(self):
        result = assess(*literal_cases()["census_equality"])
        self.assertEqual(result["point_savings"], ORACLE["census_equality_ratio"])
        self.assertEqual(result["savings_lower"], ORACLE["census_equality_ratio"])
        self.assertEqual(result["savings_upper"], ORACLE["census_equality_ratio"])

    def test_noncensus_margin_improves_on_the_completion_box(self):
        result = assess(*literal_cases()["informative_sample_bound"])
        expected = ORACLE["informative_sample"]
        self.assertEqual(result["totals"]["candidate"]["variance_upper"], expected["variance_ceiling"])
        self.assertEqual(result["totals"]["candidate"]["radius"], expected["radius"])
        self.assertEqual(result["savings_lower"], expected["sampling_lower"])
        self.assertEqual(result["savings_upper"], expected["sampling_upper"])
        self.assertLess(Fraction(expected["support_only_lower"]), Fraction(3, 10))
        self.assertGreater(Fraction(result["savings_lower"]), Fraction(3, 10))

    def test_proven_source_loss_beats_favorable_cost(self):
        result = assess([stratum("s", 1, ["a"])], {"a": observed(16, source="loss")})
        self.assertEqual(result["traffic"], "meets")
        self.assertEqual(result["decision"], "misses")
        self.assertEqual(result["audit"]["source_losses"], 1)

    def test_contradicted_support_stops_admission(self):
        with self.assertRaisesRegex(ValueError, "contradicts"):
            assess([stratum("bounded", 2, ["a"], (16, 19))], {"a": observed(20)})

    def test_omitted_unassigned_or_repeated_cluster_stops_admission(self):
        for name, design, values in (
            ("omitted", [stratum("s", 2, ["a", "b"])], {"a": observed(18)}),
            ("extra", [stratum("s", 2, ["a"])], {"a": observed(18), "extra": observed(18)}),
            ("repeated", [stratum("s", 2, ["a"]), stratum("t", 2, ["a"])], {"a": observed(18)}),
        ):
            with self.subTest(name=name), self.assertRaises(ValueError):
                assess(design, values)

    def test_exact_enumeration_covers_prespecified_frames_in_both_directions(self):
        result = enumerate_samples()
        expect = ORACLE["enumeration"]
        self.assertEqual(result["fixed_frames"], expect["frame_count"])
        self.assertEqual(result["samples"], expect["samples_checked"])
        self.assertEqual(result["missing_cost_projections"], expect["missing_cost_projections_checked"])
        for limits in (result["worst_noncoverage_each_direction"], result["worst_missing_noncoverage_each_direction"]):
            self.assertTrue(all(Fraction(rate) <= Fraction(expect["maximum_noncoverage_each_direction"]) for rate in limits))


if __name__ == "__main__":
    if sys.argv[1:] == ["--report"]:
        report = {"scope": ORACLE["scope"], "empirical_primary_credit": ORACLE["empirical_primary_credit"],
                  "literals": {key: assess(*value) for key, value in literal_cases().items()},
                  "enumeration": enumerate_samples()}
        print(json.dumps(report, sort_keys=True, indent=2))
    else:
        unittest.main()

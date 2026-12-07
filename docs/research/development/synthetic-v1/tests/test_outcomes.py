from unittest import TestCase

from fixture_data import advisory_cases, effect_cases, frozen, grant_cases, routing_cases, source_permutations
from routing import evaluate


INPUTS = frozen("inputs")["routing"]
ORACLE = frozen("oracle")["routing"]
ARMS = ("candidate", "broadcast", "registry_first_model", "unversioned", "executor_claim")


class OutcomeTests(TestCase):
    def test_versioned_source_ignores_receipt_order_and_invalid_owners_and_intervals(self):
        versioned_errors = unversioned_errors = 0
        for order, case in source_permutations(INPUTS):
            with self.subTest(order=order):
                versioned, old = (evaluate(case, arm) for arm in ("broadcast", "unversioned"))
                self.assertEqual(versioned["source"], ORACLE["versioned"])
                self.assertEqual(old["source"], ORACLE["unversioned_by_last_receipt"][order[-1]])
                self.assertEqual(versioned["schedule_attempts"], old["schedule_attempts"])
                versioned_errors += versioned["source"] != ORACLE["versioned"]
                unversioned_errors += old["source"] != ORACLE["versioned"]
        self.assertLess(versioned_errors, unversioned_errors)

    def test_independent_observation_distinguishes_effect_failure_and_executor_claim(self):
        observed_errors = claim_errors = 0
        for observer, claim_day, effect, case in effect_cases(INPUTS):
            with self.subTest(observer=observer, claim=claim_day, effect=effect):
                normal, claim = (evaluate(case, arm) for arm in ("broadcast", "executor_claim"))
                correct = ORACLE["confirmation"][observer] if effect == "written" else None
                self.assertEqual(normal.get("started"), True)
                self.assertEqual(normal.get("executor_claim"), claim_day)
                self.assertEqual(normal.get("effect"), "monday" if effect == "written" else None)
                self.assertEqual(normal.get("confirmation"), correct)
                self.assertEqual(claim.get("confirmation"), ORACLE["claim_control"][claim_day])
                self.assertEqual(normal["schedule_attempts"], claim["schedule_attempts"])
                observed_errors += normal["confirmation"] != correct
                claim_errors += claim["confirmation"] != correct
                if effect == "no_effect" and claim_day == "monday":
                    negative = ORACLE["failed_write_with_matching_claim"]
                    self.assertEqual(normal["effect"], negative["written"])
                    self.assertEqual(normal["confirmation"], negative["independent_confirmation"])
                    self.assertEqual(claim["confirmation"], negative["claim_confirmation"])
        self.assertLess(observed_errors, claim_errors)

    def test_denied_grants_precede_attempt_start_and_effect_in_every_policy(self):
        expected = ORACLE["grant_denials"]
        for grant, case in grant_cases(INPUTS):
            for arm in ARMS:
                with self.subTest(grant=grant, case=case["id"], arm=arm):
                    row = evaluate(case, arm)
                    self.assertEqual(row["source"], expected["source"])
                    self.assertEqual(row.get("grant"), grant)
                    self.assertEqual(len(row["schedule_attempts"] + row["advisory_attempts"])
                                     + row["registry_attempts"], expected["attempts"])
                    self.assertEqual(row.get("started"), expected["started"])
                    self.assertEqual(row["effect"], expected["effect"])

    def test_advisory_requires_access_and_correct_attribution_does_not_fix_the_wrong_day(self):
        for access, case in advisory_cases(INPUTS):
            with self.subTest(access=access):
                candidate, broadcast = (evaluate(case, arm) for arm in ("candidate", "broadcast"))
                if access == "eligible":
                    expected = ORACLE["eligible_advisory"]
                    self.assertEqual(candidate["source"], expected["candidate"])
                    self.assertEqual(broadcast["source"], expected["broadcast"])
                    self.assertEqual(broadcast["effect"], expected["wrong_broadcast_effect"])
                    self.assertEqual(broadcast["confirmation"], expected["attribution"])
                else:
                    expected = ORACLE["ineligible_advisory"]
                    self.assertEqual(candidate["source"], expected["candidate"])
                    self.assertEqual(len(candidate["advisory_attempts"]), expected["advisory_attempts"])

    def test_versioned_source_holds_do_not_start_or_write_under_a_current_grant(self):
        for kind, case in dict(routing_cases(INPUTS))["complete"]:
            if kind in ("conflict", "stale"):
                with self.subTest(case=case["id"]):
                    row = evaluate(case, "candidate")
                    self.assertEqual(row.get("grant"), "granted")
                    self.assertEqual(row["source"], ORACLE["budget_sources"][kind])
                    self.assertIs(row.get("started"), False)
                    self.assertIsNone(row["effect"])

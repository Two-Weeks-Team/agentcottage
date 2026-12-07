from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

from fixture_data import frozen
from m2 import run_case


INPUTS = frozen("inputs")["m2"]
ORACLE = frozen("oracle")["m2"]


class M2Tests(TestCase):
    def check_cases(self, cases):
        for scenario in cases:
            with self.subTest(scenario=scenario), TemporaryDirectory() as directory:
                directory = Path(directory)
                actual = run_case(scenario, INPUTS, directory)
                expected = ORACLE[scenario]
                self.assertEqual({key: actual.get(key) for key in expected}, expected)
                target = directory / INPUTS["target_name"]
                text = INPUTS["baseline"] + INPUTS["appendix"] * expected["effects"]
                self.assertEqual(target.read_bytes(), text.encode())
                if scenario == "lost_issue_and_apply_ack":
                    self.assertIsNotNone(actual["first_receipt_sha256"])
                    self.assertEqual(actual["recovered_receipt_sha256"], actual["first_receipt_sha256"])
                    self.assertEqual(actual["replayed_effect_disposition"], "already_applied")

    def test_committed_receipt_and_effect_survive_discarded_acks_and_restart(self):
        self.check_cases([INPUTS["cases"][0]])

    def test_unreachable_or_revoked_authority_does_not_start_or_change_target(self):
        self.check_cases(INPUTS["cases"][1:3])

    def test_wrong_observer_and_altered_receipt_do_not_establish_authorized_completion(self):
        self.check_cases(INPUTS["cases"][3:])

import unittest

from audit import reconcile


class AccountingOracle(unittest.TestCase):
    delivered = (1, "route", "ordinary", "a" * 64, 0, "delivered")
    invalid = (1, "route", "ordinary", "b" * 64, 2, "invalid")
    unrecorded = (2, "route", "ordinary", "c" * 64, 0, "unrecorded")
    current = ("ordinary", "complete", "current")
    frozen = ("ordinary", "complete", "frozen")

    def test_equal_projection_in_two_arms_preserves_both_attempts(self):
        report = reconcile(
            [self.delivered, self.delivered],
            [(self.current, self.delivered, 1), (self.frozen, self.delivered, 1)],
        )
        self.assertEqual(report, {
            "attempts": 2,
            "charges": 2,
            "ambiguous_context_tuples": 1,
            "ambiguous_context_occurrences": 2,
        })

    def test_omitted_duplicate_occurrence_refuses(self):
        with self.assertRaisesRegex(ValueError, "multisets differ"):
            reconcile([self.delivered, self.delivered], [(self.current, self.delivered, 1)])

    def test_extra_meter_occurrence_refuses(self):
        with self.assertRaisesRegex(ValueError, "multisets differ"):
            reconcile(
                [self.delivered],
                [(self.current, self.delivered, 1), (self.frozen, self.delivered, 1)],
            )

    def test_failed_and_unrecorded_contacts_are_charged(self):
        report = reconcile(
            [self.invalid, self.unrecorded],
            [(self.current, self.invalid, 1), (self.frozen, self.unrecorded, 1)],
        )
        self.assertEqual(report["charges"], 2)
        self.assertEqual(report["ambiguous_context_occurrences"], 0)

    def test_zero_charge_on_a_failed_contact_refuses(self):
        with self.assertRaisesRegex(ValueError, "exactly one contact"):
            reconcile([self.invalid], [(self.current, self.invalid, 0)])


if __name__ == "__main__":
    unittest.main()

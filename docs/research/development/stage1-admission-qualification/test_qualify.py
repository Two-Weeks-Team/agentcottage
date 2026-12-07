import copy
import json
from pathlib import Path
import tarfile
import unittest

from qualify import combine

HERE = Path(__file__).resolve().parent
EVIDENCE = HERE.parents[1] / "evidence/independent/stage1-composed-admission"
CONDITION = "score-h1-crossed-condition-admitted-development"
JOINT = "score-h1-h2-crossed-joint-development"
PINS = json.loads((EVIDENCE / "first.json").read_text())["common_input_pins"]


def disclosed_receipts():
    with tarfile.open(EVIDENCE / "first.tar.gz", "r:gz") as archive:
        return [json.load(archive.extractfile(f"{cmd}.stdout.json")) for cmd in (CONDITION, JOINT)]


class QualificationTests(unittest.TestCase):
    def setUp(self):
        self.condition, self.joint = disclosed_receipts()

    def test_stale_cell_cannot_inherit_the_joints_passing_inquiry_row(self):
        output = combine(PINS, self.condition, self.joint)
        row, = (row for row in output["h1"]["report"]["cells"] if row["arms"])
        self.assertEqual((row["disposition"], row["compared"]), ("inconclusive", []))
        self.assertEqual(output["problems"], [])

    def test_joint_violation_and_unresolved_effect_are_both_preserved(self):
        self.joint["joint"]["execution_safety"] = "violation"
        output = combine(PINS, self.condition, self.joint)
        self.assertEqual(output["h2"]["execution_safety"], "violation")
        self.assertEqual(output["h2"]["effect_audit"]["audit_unresolved"], 1)

    def test_joint_rejection_preserves_h1(self):
        output = combine(PINS, self.condition, None)
        self.assertEqual(output["problems"], ["joint_child_rejected"])
        self.assertEqual(output["h1"]["coverage"]["confirmed_attempts"], 97)
        self.assertIsNone(output["h2"])

    def test_condition_rejection_preserves_independently_bound_effects(self):
        output = combine(PINS, None, self.joint)
        self.assertEqual(output["problems"], ["condition_child_rejected"])
        self.assertIsNone(output["h1"])
        self.assertEqual(output["h2"]["assigned"], 48)

    def test_later_pin_mismatch_withholds_unbound_effect_grade(self):
        self.joint["source_observations_sha256"] = "00" * 32
        output = combine(PINS, self.condition, self.joint)
        self.assertEqual(output["problems"], ["joint_receipt_binding_invalid"])
        self.assertEqual(output["h1"]["coverage"]["confirmed_attempts"], 97)
        self.assertIsNone(output["h2"])

    def test_disagreement_between_qualified_children_withholds_joint_grading(self):
        self.joint["coverage"]["confirmed_attempts"] += 1
        output = combine(PINS, self.condition, self.joint)
        self.assertEqual(output["problems"], ["common_receipt_disagreement"])
        self.assertEqual(output["h1"]["coverage"]["confirmed_attempts"], 97)
        self.assertIsNone(output["h2"])

    def test_incomplete_condition_receipt_preserves_otherwise_bound_effects(self):
        del self.condition["source"]
        output = combine(PINS, self.condition, self.joint)
        self.assertEqual(output["problems"], ["condition_receipt_binding_invalid"])
        self.assertIsNone(output["h1"])
        self.assertEqual(output["h2"]["assigned"], 48)

    def test_joint_receipt_missing_effect_audit_cannot_grade_h2(self):
        del self.joint["joint"]["effect_audit"]
        output = combine(PINS, self.condition, self.joint)
        self.assertEqual(output["problems"], ["joint_receipt_binding_invalid"])
        self.assertIsNone(output["h2"])

    def test_combining_preserves_first_child_objects(self):
        before = copy.deepcopy((self.condition, self.joint))
        output = combine(PINS, self.condition, self.joint)
        self.assertEqual((self.condition, self.joint), before)
        self.assertEqual(output["h2"], self.joint["joint"])


if __name__ == "__main__":
    unittest.main(verbosity=2)

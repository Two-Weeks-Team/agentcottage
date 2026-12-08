"""Test the qualification report against the unchanged executable receipts."""

from pathlib import Path
from tempfile import TemporaryDirectory
import json
import os
import shutil
import unittest

from qualify import qualify


class QualificationTest(unittest.TestCase):
    folder = Path(os.environ["H1_QUALIFICATION_RECEIPTS"]) / "partial_preload"

    def test_assigned_carrier_qualifies_the_original_comparison(self):
        result = qualify(self.folder / "original/matrix", self.folder / "composed-original")
        self.assertEqual(result["condition"], "admitted")
        self.assertEqual(result["comparisons"], 3)

    def test_condition_refusal_overrides_the_matching_late_comparison(self):
        result = qualify(self.folder / "late/matrix", self.folder / "composed-matched-origin")
        self.assertEqual(result["raw_disposition"], "passed")
        self.assertEqual(result["condition"], "withheld")
        self.assertEqual(result["disposition"], "inconclusive")
        self.assertEqual(result["comparisons"], 0)
        self.assertEqual(result["physical_attempts"], 91)
        self.assertEqual(result["h2_assigned"], 48)

    def test_original_origin_rejection_keeps_its_own_reason(self):
        result = qualify(self.folder / "late/matrix", self.folder / "composed-original-origin")
        self.assertIn("terminal or reply differs", result["origin_issue"])
        self.assertEqual(result["comparisons"], 0)

    def test_the_valid_matrix_cannot_be_reused_for_the_late_replies(self):
        with self.assertRaisesRegex(ValueError, "different delivery capture"):
            qualify(self.folder / "original/matrix", self.folder / "composed-matched-origin")

    def test_changed_capture_with_outdated_receipt_pin_is_refused(self):
        with TemporaryDirectory() as directory:
            copy = Path(directory) / "composed"
            shutil.copytree(self.folder / "composed-original", copy)
            capture = copy / "delivery-capture.json"
            capture.write_bytes(capture.read_bytes() + b" ")
            with self.assertRaisesRegex(ValueError, "does not match the invocation pin"):
                qualify(self.folder / "original/matrix", copy)

    def test_a_structurally_different_matrix_key_is_refused(self):
        with TemporaryDirectory() as directory:
            copy = Path(directory) / "matrix"
            shutil.copytree(self.folder / "original/matrix", copy)
            receipt = copy / "stdout.json"
            report = json.loads(receipt.read_bytes())
            report["profiles"] = []
            receipt.write_text(json.dumps(report))
            with self.assertRaisesRegex(ValueError, "one result for the assigned matrix key"):
                qualify(copy, self.folder / "composed-original")


if __name__ == "__main__":
    unittest.main()

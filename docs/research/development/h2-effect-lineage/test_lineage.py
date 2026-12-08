import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from replay import collect, load_fixture


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())


class EffectLineage(unittest.TestCase):
    def check_expected(self, row):
        self.assertEqual([row[column] for column in ORACLE["columns"]], ORACLE["cases"][row["id"]])

    def test_equal_initial_and_final_bytes_do_not_fix_the_assigned_effect(self):
        fixture = load_fixture()
        with TemporaryDirectory() as scratch:
            rows = [collect(case, 81, Path(scratch) / case["id"]) for case in fixture["cases"][:3]]
        self.assertEqual(len({row["available_evidence"]["initial_read"]["sha256"] for row in rows}), 1)
        self.assertEqual(len({row["available_evidence"]["final_read"]["sha256"] for row in rows}), 1)
        for row in rows:
            with self.subTest(case=row["id"]):
                self.check_expected(row)

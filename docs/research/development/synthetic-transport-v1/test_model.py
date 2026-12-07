import json
from pathlib import Path
from unittest import TestCase

from model import study


ROOT = Path(__file__).parent
CONFIG = json.loads((ROOT / "inputs.json").read_text())
ORACLE = json.loads((ROOT / "oracle.json").read_text())


class TransportTests(TestCase):
    def test_the_same_workload_crosses_delivery_channels_independently(self):
        result = study(CONFIG)
        results = result.get("profiles", {})
        self.assertCountEqual(results, ORACLE["profiles"])
        case_ids = None
        for spec in CONFIG["profiles"][:4]:
            with self.subTest(profile=spec["id"]):
                row = results[spec["id"]]
                observed = [row[key] for key in ORACLE["profile_columns"]]
                self.assertEqual(observed, ORACLE["profiles"][spec["id"]])
                ids = [entry["case_id"] for entry in row["cases"]]
                self.assertEqual(len(set(ids)), 12)
                if case_ids is None:
                    case_ids = ids
                else:
                    self.assertEqual(ids, case_ids)

    def test_attributable_proof_traffic_changes_the_fixed_budget_gate(self):
        result = study(CONFIG).get("profiles", {})
        for spec in CONFIG["profiles"][4:]:
            with self.subTest(profile=spec["id"]):
                self.assertIn(spec["id"], result)
                row = result[spec["id"]]
                self.assertEqual([row[key] for key in ORACLE["profile_columns"]], ORACLE["profiles"][spec["id"]])
                self.assertEqual(row["candidate_upstream"], sum(case["upstream"] for case in row["cases"]))

    def test_first_peer_agreement_can_hide_a_dishonest_coverage_proof(self):
        expected = ORACLE["dishonest"]
        rows = study(CONFIG).get("dishonest_proof", [])
        self.assertEqual(len(rows), expected["pairs"])
        for row in rows:
            with self.subTest(root=row["case_id"]):
                self.assertEqual(row["expected_source"], expected["expected"])
                self.assertEqual(row["assumption"], "authenticated_but_dishonest_issuer")
                self.assertEqual(row["candidate"]["source"], expected["candidate_source"])
                self.assertEqual(row["candidate"]["confirmation"], expected["candidate_confirmed_effect"])
                self.assertEqual(row["broadcast"]["source"], expected["broadcast_source"])
                self.assertEqual(row["registry_first_model"]["source"], expected["registry_first_source"])

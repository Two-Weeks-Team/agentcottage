"""Check the separation between ordinary offers and fixture truth."""

import json
import unittest

from faults import fault_offers


def original(width):
    return {f"route-{index}": json.dumps({"sequence": index + 1, "route": f"route-{index}", "response": {
        "status": "delivered", "receipt": {"day": 80, "revision": 1, "owner": "schedule", "from": 1, "until": 20},
        "attachments": [{"witness": 2}, {"witness": 3}] if index == 0 else [],
    }}) for index in range(width)}


class LocalFaultContract(unittest.TestCase):
    def test_two_missing_attachments_keep_ordinary_reply_bytes_semantics(self):
        offers, truth = fault_offers(original(3), "attachments_only", {"day": 81, "revision": 9})
        self.assertEqual([json.loads(raw)["response"]["status"] for raw in offers.values()], ["delivered"] * 3)
        self.assertEqual([json.loads(raw)["response"]["attachments"] for raw in offers.values()], [[], [], []])
        self.assertEqual(truth["route-0"]["day"], 80)

    def test_hidden_revision_changes_truth_without_changing_any_offer(self):
        update = {"day": 81, "revision": 9}
        observed, current = fault_offers(original(4), "two_timeouts", update)
        alternate, hidden = fault_offers(original(4), "hidden_newer", update)
        self.assertEqual(alternate, observed)
        self.assertEqual(json.loads(observed["route-0"])["response"], {"status": "unavailable"})
        self.assertEqual(json.loads(observed["route-1"])["response"], {"status": "unavailable"})
        self.assertEqual(current["route-0"]["day"], 80)
        self.assertEqual(hidden["route-0"]["day"], 81)

    def test_late_quorum_is_literal_and_only_on_third_route(self):
        baseline = original(4)
        offers, _ = fault_offers(baseline, "late_quorum", {"day": 81, "revision": 9})
        expected = json.loads(baseline["route-0"])["response"]["attachments"]
        self.assertEqual(json.loads(offers["route-2"])["response"]["attachments"], expected)
        self.assertEqual(json.loads(offers["route-3"])["response"]["attachments"], [])


if __name__ == "__main__":
    unittest.main()

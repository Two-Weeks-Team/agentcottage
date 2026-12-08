"""Verify the frozen assignment grid before any subprocess comparisons."""

from collections import Counter
import json
from pathlib import Path
import unittest

from replay_grid import profiles


CONTRACT = json.loads(Path(__file__).with_name("contract.json").read_bytes())


class AssignedProfiles(unittest.TestCase):
    def test_each_registry_witness_and_mask_appears_once(self):
        assigned = [row for witness in (1, 2, 3) for row in profiles(CONTRACT, witness) if row["first_loss_mask"] is not None]
        keys = {(row["registry"], row["witness"], row["first_loss_mask"]) for row in assigned}
        self.assertEqual(len(keys), len(assigned))
        self.assertEqual(len(assigned), 144)
        self.assertEqual(Counter(row["registry"] for row in assigned), {"complete": 48, "intermittent": 48, "unavailable": 48})
        self.assertEqual({row["timeout_mask"] for row in assigned if row["registry"] == "intermittent"}, {5})
        self.assertEqual(Counter(row["candidate"] for row in assigned), {16: 9, 17: 36, 18: 54, 19: 36, 20: 9})

    def test_total_loss_is_a_separately_retained_control(self):
        controls = [row for witness in (1, 2, 3) for row in profiles(CONTRACT, witness) if row["first_loss_mask"] is None]
        self.assertEqual(len(controls), 1)
        self.assertEqual((controls[0]["witness"], controls[0]["candidate"], controls[0]["frozen"]), (1, 26, 30))


if __name__ == "__main__":
    unittest.main()

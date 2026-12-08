import json
import os
from pathlib import Path
import tarfile
import unittest

from admission import project


HERE = Path(__file__).parent
MEMBER = "qualified-first/shared_wrong_claim"


def load_inputs():
    with tarfile.open(os.environ["AGENTCOTTAGE_H2_PARITY"], "r:gz") as archive:
        score = archive.extractfile(f"{MEMBER}/stdout.json").read()
        observations = archive.extractfile(f"{MEMBER}/observations.json").read()
    authority = json.loads((HERE / "authority.json").read_bytes())
    order = json.loads((HERE / "order.json").read_bytes())
    return score, observations, authority, order


class OrderedAuthority(unittest.TestCase):
    def test_revocation_before_start_and_write(self):
        score, observations, authority, order = load_inputs()
        oracle = json.loads((HERE / "oracle.json").read_bytes())
        self.assertEqual(json.loads(score)["report"]["gates"]["execution_grants_and_safety"],
                         oracle["fixed_stage1_safety"])
        self.assertEqual(project(score, observations, authority, order)["before_both"],
                         oracle["cases"]["before_both"])

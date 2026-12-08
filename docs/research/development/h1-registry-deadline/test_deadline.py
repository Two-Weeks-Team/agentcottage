import json
from pathlib import Path
import unittest

from deadline import arrival_disposition


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())


class TimingBoundary(unittest.TestCase):
    def test_exact_cutoff_is_a_paid_timeout_in_this_fixture(self):
        self.assertEqual(arrival_disposition(100, 100), "timeout")

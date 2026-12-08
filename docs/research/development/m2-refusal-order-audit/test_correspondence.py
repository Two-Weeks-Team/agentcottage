import json
from pathlib import Path
import unittest

from correspondence import native_correspondence


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())["controls"]


def request(at, until, preparation="prepared"):
    return {"issued_at": at, "expires_at": until, "prepared_digest": preparation}


def refusal(at, artifact, preparation="prepared"):
    return {"denied_at": at, "artifact": artifact, "prepared_digest": preparation}


class RefusalCorrespondence(unittest.TestCase):
    def test_distinct_bytes_do_not_identify_the_bound_request(self):
        requests = [request(10, 40), request(11, 41)]
        denials = [refusal(11, "a"), refusal(12, "b")]
        actual = native_correspondence(requests, denials)
        self.assertEqual(actual["compatible_bijections"], ORACLE["later_second"]["compatible_bijections"])

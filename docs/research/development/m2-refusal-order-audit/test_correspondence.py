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

    def test_equal_bytes_can_occupy_two_independently_counted_slots(self):
        requests = [request(10, 40), request(10, 40)]
        denials = [refusal(10, "shared"), refusal(10, "shared")]
        actual = native_correspondence(requests, denials)
        self.assertEqual(actual["compatible_edges"], ORACLE["retained_same_second"]["compatible_edges"])
        self.assertEqual(actual["compatible_bijections"], ORACLE["retained_same_second"]["compatible_bijections"])

    def test_half_open_disjoint_intervals_can_leave_one_conditional_pairing(self):
        requests = [request(10, 20), request(20, 30)]
        denials = [refusal(19, "a"), refusal(20, "b")]
        actual = native_correspondence(requests, denials)
        self.assertEqual(actual["compatibility_matrix"], [[True, False], [False, True]])
        self.assertEqual(actual["compatible_edges"], ORACLE["disjoint_windows"]["compatible_edges"])
        self.assertEqual(actual["compatible_bijections"], ORACLE["disjoint_windows"]["compatible_bijections"])

    def test_missing_occurrence_remains_unresolved_and_foreign_preparation_has_no_edge(self):
        requests = [request(10, 40), request(10, 40)]
        actual = native_correspondence(requests, [refusal(11, "a")])
        self.assertIsNone(actual["compatible_bijections"])
        foreign = native_correspondence(requests, [refusal(11, "a"), refusal(12, "b", "foreign")])
        self.assertEqual(foreign["compatible_bijections"], 0)
        self.assertEqual(foreign["compatibility_matrix"][1], [False, False])

from copy import deepcopy
import os
from pathlib import Path
import unittest

from fixtures import ORACLE, control_fixtures, pinned, reference, split_fixture
from projection import INQUIRY, project, run_case


class ProjectionTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        archive = Path(os.environ["AGENTCOTTAGE_R21_ARCHIVE"]).resolve()
        cls.binary = archive / "docs/research/r2/target/release/agentcottage-research"
        pinned(cls.binary, ORACLE["release_sha256"])
        cls.cases, cls.historical = reference(archive)

    def test_registry_coverage_is_obtained_before_schedule_skip(self):
        base = next(case for case in self.cases if case["id"] == ORACLE["variant_base"])
        name, directory, replies = next(control_fixtures(base))
        expected = ORACLE["controls"][name]
        actual_requests = []

        def dispatch(kind, endpoint):
            actual_requests.append((kind, endpoint))
            self.assertEqual(actual_requests, [("registry", ORACLE["registry_endpoint"])])
            return replies[endpoint]

        result = project(self.binary, directory, "selective", dispatch)
        self.assertEqual([item["endpoint"] for item in result["requests"]], expected["requests"])
        self.assertEqual(result["inquiry"]["grant"], expected["grant"])
        self.assertEqual(result["inquiry"]["source"], expected["source"])
        self.assertIsNone(result["phases"][0]["input"]["coverage"])
        self.assertEqual(result["phases"][-1]["input"]["coverage"], replies["registry"]["body"])
        self.assertTrue(all(route["receipt"] is None for stage in result["phases"] for route in stage["input"]["routes"]))

    def test_all_visible_inquiries_match_and_stratum_is_inert(self):
        matched = 0
        for case in self.cases:
            directory, replies = split_fixture(case)
            for arm, archived in self.historical[case["id"]].items():
                with self.subTest(case=case["id"], arm=arm):
                    inquiry = {field: archived[field] for field in INQUIRY}
                    dispatch = lambda _kind, endpoint: replies[endpoint]
                    visible = project(self.binary, directory, arm, dispatch)
                    neutral = project(self.binary, {**directory, "stratum": "ordinary"}, arm, dispatch)
                    self.assertEqual(visible["inquiry"], inquiry)
                    self.assertEqual(neutral["inquiry"], inquiry)
                    expected = (["registry"] if archived["registry_lookups"] else []) + archived["attempts"]
                    self.assertEqual([request["endpoint"] for request in visible["requests"]], expected)
                    self.assertEqual(neutral["requests"], visible["requests"])
                    matched += 1
        self.assertEqual(matched, ORACLE["expected_public_projections"])

    def test_literal_controls_preserve_attempts_and_legacy_loss_disposition(self):
        base = next(case for case in self.cases if case["id"] == ORACLE["variant_base"])
        runs = {}
        for name, directory, replies in control_fixtures(base):
            with self.subTest(control=name):
                run = project(self.binary, directory, "selective", lambda _kind, endpoint: replies[endpoint])
                runs[name] = run
                expect = ORACLE["controls"][name]
                self.assertEqual([call["endpoint"] for call in run["requests"]], expect["requests"])
                self.assertEqual(run["phases"][-1]["exit"], expect["last_exit"])
                result = run["inquiry"] or {"grant": None, "source": None}
                self.assertEqual(result["grant"], expect["grant"])
                self.assertEqual(result["source"], expect["source"])
                if "full_case_exit" in expect:
                    eager = deepcopy(base)
                    eager["coverage"] = replies["registry"]["body"]
                    eager["routes"][0]["receipt"] = replies["versioned-schedule"]["body"]
                    code, _, result, _ = run_case(self.binary, eager)
                    self.assertEqual(code, expect["full_case_exit"])
                    self.assertIsNone(result)
        self.assertEqual(runs["valid_coverage"], runs["malformed_uncontacted"])
        self.assertEqual(runs["complete_empty_route"]["phases"], runs["timed_out_route"]["phases"])
        self.assertEqual(runs["complete_empty_route"]["requests"][-1]["outcome"], "empty")
        self.assertEqual(runs["timed_out_route"]["requests"][-1]["outcome"], "timeout")

    def test_start_rejects_private_bytes_and_unrecorded_route_is_metered(self):
        directory, replies = split_fixture(self.cases[0])
        del replies[ORACLE["schedule_endpoint"]]
        future = deepcopy(directory)
        future["routes"][0]["receipt"] = None
        dispatch = lambda _kind, endpoint: replies[endpoint]
        with self.assertRaisesRegex(ValueError, "response or fault data"):
            project(self.binary, future, "selective", dispatch)
        missing = project(self.binary, directory, "selective", dispatch)
        self.assertEqual([request["outcome"] for request in missing["requests"]], ["empty", "unrecorded"])

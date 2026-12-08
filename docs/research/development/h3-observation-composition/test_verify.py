"""Test exact fixture admission through the public development checker."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


HERE = Path(__file__).resolve().parent


class ProjectionOracle(unittest.TestCase):
    def invoke(self, document):
        data = (json.dumps(document, sort_keys=True) + "\n").encode()
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "observations.json"
            path.write_bytes(data)
            return subprocess.run(
                [sys.executable, "-B", HERE / "verify.py", self.fixture, path, sha256(data).hexdigest()],
                capture_output=True, timeout=5,
            )

    def test_admitted_projection(self):
        result = self.invoke(self.observation)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stderr, b"")
        report = json.loads(result.stdout)
        self.assertEqual({key: report[key] for key in self.oracle["admission"]}, self.oracle["admission"])

    def test_repinned_source_disagreements(self):
        base = self.observation
        context, staffed = base["episodes"]
        pending_case = {**staffed["cases"][0], "proof_ref": "fixture-unreturned-proof"}

        def modify(index, **changes):
            altered = deepcopy(base)
            altered["episodes"][index].update(changes)
            return altered

        controls = {
            "drop_recovery": modify(0, events=context["events"][:-1]),
            "passive_as_active": modify(0, events=[{**row, "category": "oversight"} for row in context["events"]]),
            "erase_cost_upper": modify(0, missing_cost_upper_minor=0),
            "fake_exact_on_missing_episode": {**base, "episodes": base["episodes"] + [{**staffed, "episode_id": "private-episode-0-2"}]},
            "invent_pending_evaluation": modify(0, cases=[pending_case]),
            "change_returned_proof": modify(1, cases=[{**staffed["cases"][0], "proof_ref": "fixture-foreign-proof"}]),
            "change_completion": modify(1, cases=[{**staffed["cases"][0], "completion_unix_ms": 1050001}]),
            "erase_stop": modify(0, stop=None),
            "erase_incident": modify(0, incidents=[]),
            "omit_captured_episode": {**base, "episodes": [staffed]},
            "claim_live_scope": {**base, "evidence_kind": "independently_observed"},
        }
        self.assertEqual(controls.keys(), self.oracle["refusals"].keys())
        for name, document in controls.items():
            with self.subTest(control=name):
                result = self.invoke(document)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertEqual(result.stdout, b"")
                self.assertEqual(result.stderr.decode().strip(), self.oracle["refusals"][name])


if __name__ == "__main__":
    ProjectionOracle.fixture = Path(sys.argv.pop(1)).resolve()
    ProjectionOracle.observation = json.loads((ProjectionOracle.fixture / "observations.json").read_bytes())
    ProjectionOracle.oracle = json.loads((HERE / "oracle.json").read_bytes())
    unittest.main()

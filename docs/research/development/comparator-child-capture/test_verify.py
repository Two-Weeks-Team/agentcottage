"""Check the public verification CLI against the pinned literal oracle."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


HERE = Path(__file__).resolve().parent


class CaptureOracle(unittest.TestCase):
    def compare(self, record):
        raw = (json.dumps(record, sort_keys=True) + "\n").encode()
        with tempfile.TemporaryDirectory() as folder:
            capture = Path(folder) / "capture.json"
            capture.write_bytes(raw)
            result = subprocess.run(
                [sys.executable, "-B", str(HERE / "verify.py"), str(self.archive), str(capture), sha256(raw).hexdigest()],
                capture_output=True, check=False, timeout=5,
            )
        return result

    def test_observed_stand_in(self):
        result = self.compare(self.capture)
        self.assertEqual(result.returncode, self.oracle["valid"]["exit"], result.stderr)
        self.assertEqual(result.stderr, b"")
        report = json.loads(result.stdout)
        for key in ("observed_child_inputs", "charged_reached_requests", "independent_comparator_credit"):
            self.assertEqual(report[key], self.oracle["valid"][key])

    def test_repinned_invalid_controls(self):
        def make_controls(base):
            def edit_child(key, value):
                return {**base, "child": {**base["child"], key: value}}

            child = base["child"]
            turns = child["turns"]
            reparsed = deepcopy(turns)
            raw = turns[1]["reply"]
            changed = json.dumps(json.loads(raw)) + "\n"
            self.assertNotEqual(raw, changed)
            self.assertEqual(json.loads(raw), json.loads(changed))
            reparsed[1]["reply"] = changed
            mislabeled = deepcopy(turns)
            request = json.loads(turns[0]["request"])
            request["sequence"] = True
            mislabeled[0]["request"] = json.dumps(request) + "\n"
            startup = json.loads(child["startup"])
            startup["reply"] = json.loads(turns[0]["reply"])
            return {
                "normalized_only": {**base, "child": None, "normalized_values": [json.loads(turn["reply"]) for turn in turns]},
                "same_parsed_response": edit_child("turns", reparsed),
                "omitted_input": edit_child("turns", turns[:-1]),
                "swapped_inputs": edit_child("turns", [turns[1], turns[0], turns[2]]),
                "startup_with_reply": edit_child("startup", json.dumps(startup) + "\n"),
                "other_launch_binary": {**base, "executable_sha256": "b" * 64},
                "other_launch_adapter": {**base, "driver_sha256": "a" * 64},
                "other_run": {**base, "run": "foreign-run"},
                "missing_terminal": edit_child("terminal", ""),
                "boolean_dispatch_ordinal": edit_child("turns", mislabeled),
            }

        controls = make_controls(self.capture)
        self.assertEqual(controls.keys(), self.oracle["invalid"].keys())
        for control, modified in controls.items():
            with self.subTest(control=control):
                result = self.compare(modified)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertEqual(result.stdout, b"")
                self.assertEqual(result.stderr.decode().strip(), self.oracle["invalid"][control])


if __name__ == "__main__":
    CaptureOracle.archive = Path(sys.argv.pop(1))
    CaptureOracle.capture = json.loads(Path(sys.argv.pop(1)).read_bytes())
    CaptureOracle.oracle = json.loads((HERE / "oracle.json").read_bytes())
    unittest.main()

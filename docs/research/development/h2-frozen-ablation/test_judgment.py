from hashlib import sha256
import json
import unittest

from judgment import legacy_confirmations, local_confirmation


SCOPE = {"case": "root", "run": "fixture-run", "target": "fixture:target"}
EXPECTED = {"target": SCOPE["target"], "day": 81}
INQUIRY = {"case": SCOPE["case"], "source": {"disposition": "select", "day": 81}, "grant": "granted"}


def reading(day, scope=SCOPE, reader="independent"):
    body = json.dumps({"schema": "agentcottage.h2.effect-file.v1", "scope": scope, "day": day})
    return {"scope": scope, "reader": reader, "bytes": body, "sha256": sha256(body.encode()).hexdigest()}


class Boundaries(unittest.TestCase):
    def test_filtered_absence_and_raw_wrong_day_have_different_errors(self):
        model = {"executor_claim": {**EXPECTED, "day": 80}, "confirmation": None}
        verdict = legacy_confirmations(model, EXPECTED)
        self.assertTrue(verdict["raw"]["unsupported"])
        self.assertFalse(verdict["emitted"]["unsupported"])
        self.assertTrue(verdict["raw"]["missed"] and verdict["emitted"]["missed"])

    def test_wrong_actual_day_cannot_confirm_the_selection(self):
        wrong = reading(80)
        self.assertIsNone(local_confirmation(INQUIRY, wrong, wrong))

    def test_correct_scoped_independent_observation_confirms(self):
        correct = reading(81)
        self.assertEqual(local_confirmation(INQUIRY, correct, correct), EXPECTED)


if __name__ == "__main__":
    unittest.main()

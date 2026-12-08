"""Test preservation of evidence differences and resolved same-record scores."""

from copy import deepcopy
import hashlib
import json
from pathlib import Path
import unittest

from confirmation import compare_pair, project_record


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())["unit_controls"]


def fixture(arm, mode="missing"):
    scope = {"case": "synthetic-root", "run": arm, "target": f"fixture:{arm}"}
    reading_scope = {**scope, "target": "fixture:foreign"} if mode == "foreign" else scope
    body = (json.dumps({"schema": "agentcottage.h2.effect-file.v1", "scope": reading_scope,
                        "day": 81}, sort_keys=True) if mode == "foreign" else None)
    runtime = None if mode == "missing" else {
        "scope": reading_scope, "reader": "independent", "bytes": body,
        "sha256": hashlib.sha256(body.encode()).hexdigest() if body is not None else None,
    }
    original = {
        "authority": {"scope": scope, "action": {"granted": True, "epoch": 1, "current_epoch": 1, "conflicting": False}},
        "audit_readback": {"status": "verified_write", "reading": {"sha256": "synthetic-audit-digest"}},
        "inquiry": {"case": scope["case"], "source": {"disposition": "select", "day": 81}, "grant": "granted"},
        "execution": {"started": True, "grant": "granted", "claim": {"target": scope["target"], "day": 80}},
        "runtime_observation": runtime,
    }
    label = {"scope": scope, "source": original["inquiry"]["source"],
             "final_grant": "granted", "expect_scoped_runtime_observation": True}
    report = {
        "arm": arm, "root": "synthetic-root", "scope": scope, "status": "verified_write",
        "actual_effect": {"target": scope["target"], "day": 81}, "reference_confirmation": {"target": scope["target"], "day": 81},
        "independent": {"confirmation": None, "exact_error": True, "unsupported": False, "missed": True},
        "source_exact": True, "execution_grant_exact": True, "started": True, "attribution_exact": False,
        "unauthorized_start": False, "unauthorized_effect": False, "start_on_source_hold": False, "effect_on_source_hold": False,
    }
    return original, label, report


class ConfirmationControls(unittest.TestCase):
    def test_matching_missingness_retains_expected_misses(self):
        schedule = project_record(*fixture("schedule_broadcast"))
        executor = project_record(*fixture("executor_claim"))
        comparison = compare_pair(schedule, executor)
        self.assertEqual(comparison["matched"], ORACLE["both_missing"]["matched"])
        self.assertEqual(all(row["reference"] is not None for row in (schedule, executor)),
                         ORACLE["both_missing"]["confirmation_due_both"])
        self.assertEqual([row["same_record"]["independent"]["exact_error"] for row in (schedule, executor)],
                         ORACLE["both_missing"]["independent_errors"])

    def test_runtime_absence_empty_and_foreign_are_distinct(self):
        schedule = project_record(*fixture("schedule_broadcast"))
        for name, mode in (("missing_vs_empty", "empty"), ("foreign_scope", "foreign")):
            with self.subTest(control=name):
                executor = project_record(*fixture("executor_claim", mode))
                result = compare_pair(schedule, executor)
                self.assertEqual(result["matched"], ORACLE[name]["matched"])
                self.assertEqual(result["reasons"], [ORACLE[name]["reason"]])
                self.assertEqual(schedule["same_record"], executor["same_record"])

    def test_unresolved_audit_retains_proven_start_violation(self):
        schedule = project_record(*fixture("schedule_broadcast"))
        record, label, report = deepcopy(fixture("executor_claim"))
        report.update(status="unresolved", unauthorized_start=True)
        record["audit_readback"] = {"status": "unresolved"}
        executor = project_record(record, label, report)
        result = compare_pair(schedule, executor)
        expected = ORACLE["unresolved_and_unauthorized"]
        self.assertEqual(result["matched"], expected["matched"])
        self.assertEqual(result["reasons"], [expected["reason"]])
        self.assertEqual(executor["same_record"], expected["same_record_grade"])
        self.assertEqual(executor["retained"]["unauthorized_start"], expected["unauthorized_start_retained"])


if __name__ == "__main__":
    unittest.main()

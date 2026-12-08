"""Verify the working addendum against exact disclosed evidence and scope gates."""

from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess


PACKAGE = Path(__file__).resolve().parent
ROOT = PACKAGE.parents[4]
RESEARCH = ROOT / "docs/research"
EVIDENCE = RESEARCH / "evidence/independent"
DEVELOPMENT = RESEARCH / "development"
ADDENDUM = RESEARCH / "manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-03.md"


def read(path):
    return json.loads(path.read_bytes())


def exact_blob(pin):
    data = subprocess.check_output(["git", "-C", ROOT, "cat-file", "blob", f"{pin['head']}:{pin['locator']}"])
    assert sha256(data).hexdigest() == pin["sha256"], pin["locator"]
    assert data == (ROOT / pin["locator"]).read_bytes(), pin["locator"]


def verify():
    pins = read(PACKAGE / "source-pins.json")
    for pin in pins:
        exact_blob(pin)
    links = re.findall(r"\]\(([^)]+)\)", ADDENDUM.read_text())
    assert all((ADDENDUM.parent / locator.split("#", 1)[0]).is_file() for locator in links)
    r2 = (RESEARCH / "R2-FIRST-RESULT.md").read_text()
    r21 = (RESEARCH / "2026-12-07-R21-FIRST-RESULT.md").read_text()
    assert "29 vs 36" in r2 and "four false-closure source losses" in r2
    assert all(value in r21 for value in ("19 units versus 26", "28/32 versus 18/32", "zero errors versus four"))
    assert read(EVIDENCE / "release-preflights/first.json")["stage1"]["primary_outcomes"] == {"admitted": 0, "inconclusive": 99}

    h1 = read(EVIDENCE / "stage1-shared-development-broker/summary.json")
    assert h1["roots_per_profile"] == 12 and h1["three_arm_source_and_grant_decisions"] == 252
    assert h1["budget_cap"] == 18 and h1["primary_profiles_credited"] == h1["modeled_extra_addressed_preparation"] == 0
    profiles = h1["profiles"]
    expected = [(16, 16), (18, 16), (16, 23), (18, 23), (16, 30), (18, 30), (26, 30)]
    assert [(case["charges"]["candidate"], case["charges"]["frozen_r21"]) for case in profiles] == expected
    assert all(case["charges"]["schedule_broadcast"] == 26 and case["source_and_grant_exact_per_arm"] == 12 for case in profiles)
    assert sum(case["candidate_budget_pass"] for case in profiles) == 6
    assert [row["arithmetic_one_extra_candidate_charge"] for row in profiles if row["charges"]["candidate"] == 18] == [19, 19, 19]
    image = read(EVIDENCE / "image-manifest.stage1-shared-development-broker.json")
    for source in image["sources"]:
        exact_blob(source)
    assert {row["scope"] for row in image["entries"]} == {"development_fixture_observation", "conditional_arithmetic"}

    comparator = DEVELOPMENT / "comparator-child-capture"
    boundary = read(comparator / "evidence/first-report.json")
    assert boundary["observed_child_inputs"] == boundary["charged_reached_requests"] == 3
    assert boundary["independent_comparator_credit"] == 0 and len(read(comparator / "oracle.json")["invalid"]) == 10
    assert "0 != 2" in (comparator / "evidence/dispatch-red.log").read_text()

    m2_path = DEVELOPMENT / "m2-refusal-exchange/evidence"
    m2 = read(m2_path / "first.json")
    first, second = read(m2_path / "first-capture.json")["records"]
    assert first["request"] != second["request"] and first["refusal"] == second["refusal"]
    assert m2["exact_exchange_bindings"] == 2 and len(m2["exchange_attribution_refusals"]) == 7
    assert m2["authorized_effects"] == 1 and m2["new_effects_after_revocation"] == 0
    assert m2["same_start_recovered"] and m2["same_successor_pair_recovered"] and not m2["live_device_evidence"]

    h3_path = DEVELOPMENT / "h3-observation-composition/evidence"
    h3 = read(h3_path / "first-result.json")
    composition = read(h3_path / "first-admission.json")
    assert composition["pending_evaluations"] == 1 and composition["assigned_episodes"] - composition["captured_fixture_episodes"] == 16
    assert h3["assigned_slots"] == 36 and h3["verified_fixture_cases"] == 1 and h3["complete_blocks"] == h3["empirical_episodes_admitted"] == 0
    assert h3["first_block"]["current_context"]["cost"] == {"low": 40, "high": 60}
    stopped = next(row for row in read(h3_path / "observations.json")["episodes"] if row["status"] == "stopped")
    assert sum(event["end_unix_ms"] - event["start_unix_ms"] for event in stopped["events"]
               if event["category"] == "manual_recovery") == 10000
    assert (h3_path / "release-refusals.log").read_text().count("exit=2, stdout_bytes=") == 2

    metadata = read(PACKAGE / "repository-recheck.json")["commands"]
    assert all(record["exit"] == 0 for record in metadata.values())
    assert metadata["visibility"]["value"]["isPrivate"] and metadata["issues"]["value"] == []
    assert set(metadata["refs"]["value"]) == {
        "d54d8a9736b106cf8db53d9ca88387e7996ff225\trefs/heads/ComBba/agentcottage-stage1-methods-v0.11",
        "1460755873575c1ef73734065f27cad6402078ad\trefs/heads/main",
    }
    assert max(item["number"] for item in metadata["latest_drafts"]["value"]) == 53
    return {"scope": "project-internal source verification of working addendum 03",
            "document_sha256": sha256(ADDENDUM.read_bytes()).hexdigest(), "direct_source_pins": len(pins),
            "relative_links_checked": len(links), "image_source_pins": len(image["sources"]),
            "new_empirical_endpoints_admitted": 0,
            "prospective": {"H1": "inconclusive_open", "H2": "inconclusive_open", "H3": "inconclusive_open", "M2": "open"},
            "new_draft_independent_review": "open", "final_external_review": "open"}


if __name__ == "__main__":
    print(json.dumps(verify(), indent=2, sort_keys=True))

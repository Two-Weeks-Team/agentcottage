"""Compare the scratch Rust results with the frozen arithmetic oracle."""

import json
from pathlib import Path
import sys


def select(value, expected):
    assert {key: value[key] for key in expected} == expected


def check(output, oracle):
    assert output["scope"] == "synthetic_h3_test_module_only"
    report = output["report"]
    select(report, oracle["aggregate"])
    assert report["moments"] is None
    assert {arm: row["assigned_cases"] for arm, row in report["arm_summaries"].items()} == oracle["per_arm_cases"]
    first = next(block for block in report["blocks"] if block["id"] == "fixture-block-0")
    for episode in first["episodes"]:
        select(episode, oracle["first_block"][episode["arm"]])
        assert all(case["slot"] != "standard" or case["credited"] == (episode["arm"] == "staffed")
                   for case in episode["cases"])
        if episode["arm"] == "current_context":
            assert episode["status"] == "stopped" and episode["stop_effective_unix_ms"] == 1120000
            assert episode["unresolved_critical_incidents"] == 1
            assert episode["observed_quota_by_unit"] == {"synthetic-call": 3}
    paired = output["contrasts"]
    assert len(paired) == 6 and all(block["assigned_per_arm"] == 2 for block in paired)
    first_paired = next(block for block in paired if block["block_id"] == "fixture-block-0")
    for contrast in first_paired["components"]:
        select(contrast, oracle["first_block_contrasts"][contrast["control"]])
    context = next(arm for arm in first_paired["arms"] if arm["arm"] == "current_context")
    assert context["unresolved_critical_incidents"] == 1 and context["status"] == "stopped"
    return {"scope": output["scope"], "assigned_slots": report["assigned_cases"], "paired_blocks": len(paired),
            "complete_blocks": report["complete_blocks"], "unresolved_critical_incidents": report["unresolved_critical_incidents"],
            "verified_fixture_cases": report["verified_acceptable"], "first_block": oracle["first_block"],
            "first_block_contrasts": oracle["first_block_contrasts"], "empirical_episodes_admitted": 0}


if __name__ == "__main__":
    output = json.loads(Path(sys.argv[1]).read_bytes())
    oracle = json.loads(Path(__file__).with_name("oracle.json").read_bytes())
    print(json.dumps(check(output, oracle), indent=2, sort_keys=True))

"""Retain the projected inputs and frozen CLI dispositions for public controls."""

from copy import deepcopy
import json
from pathlib import Path
import sys

from fixtures import ORACLE, control_fixtures, pinned, reference, split_fixture
from projection import INQUIRY, project, run_case


def replay(archive):
    binary = archive / "docs/research/r2/target/release/agentcottage-research"
    pinned(binary, ORACLE["release_sha256"])
    cases, historical = reference(archive)
    visible = []
    for case in cases:
        directory, replies = split_fixture(case)
        for arm, old_trace in historical[case["id"]].items():
            actual = project(binary, directory, arm, lambda _kind, endpoint: replies[endpoint])
            expected = {field: old_trace[field] for field in INQUIRY}
            assert actual["inquiry"] == expected, (case["id"], arm)
            visible.append({"case": case["id"], "frozen_arm": arm, "historical_inquiry": expected, **actual})

    base = next(case for case in cases if case["id"] == ORACLE["variant_base"])
    controls = {}
    for name, public, replies in control_fixtures(base):
        controls[name] = project(binary, public, "selective", lambda _kind, endpoint: replies[endpoint])
        expect = ORACLE["controls"][name]
        if "full_case_exit" in expect:
            eager = deepcopy(base)
            eager["coverage"] = replies["registry"]["body"]
            eager["routes"][0]["receipt"] = replies["versioned-schedule"]["body"]
            exit_code, stderr, _, pin = run_case(binary, eager)
            controls[name]["eager_full_body"] = {"exit": exit_code, "stderr": stderr, "input_sha256": pin}
    return {"scope": ORACLE["scope"], "frozen_head": ORACLE["candidate_head"],
            "frozen_release_sha256": ORACLE["release_sha256"], "visible": visible, "controls": controls}


if __name__ == "__main__":
    print(json.dumps(replay(Path(sys.argv[1]).resolve()), sort_keys=True, separators=(",", ":")))

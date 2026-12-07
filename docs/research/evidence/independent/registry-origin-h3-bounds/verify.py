"""Recompute the public registry and H3 review conclusions from replay files."""

import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys


def sha(bytes_):
    return hashlib.sha256(bytes_).hexdigest()


def origin(binary, recorded, prior):
    data = recorded.read_bytes()
    replay = json.loads(data)
    summary = {}
    for variant, outcome in (("wrong_origin", "origin_rejected"), ("empty_wrong_origin", "origin_rejected"),
                             ("explicit_empty", "empty")):
        result = replay["registry"][variant]
        meter = result["meter"]
        assert [event["channel"] for event in meter] == ["registry", *["route"] * 4]
        assert [event["sequence"] for event in meter] == list(range(1, 6))
        assert all(event["charged"] == 1 for event in meter)
        assert meter[0]["outcome"] == outcome and meter[0]["decoder_exit"] == 0
        assert result["legacy"]["phases"][1]["input"]["coverage"] is None
        assert result["source"] == {"disposition": "select", "day": 81}
        summary[variant] = {"status": outcome, "coverage": None, "registry": 1, "routes": 4, "day": 81}
    for variant in ("malformed", "wrong_origin", "unrecorded"):
        current, frozen = (replay["ordinary"][variant][arm] for arm in ("current", "frozen"))
        assert current["meter"] == frozen["meter"] and len(current["meter"]) == 1
        assert current["source"] is None and frozen["source"] is None
        assert current["modern"]["exit"] == 2
    del replay["registry"]["empty_wrong_origin"], replay["registry"]["explicit_empty"]
    assert replay == json.loads(prior.read_bytes())

    claim = replay["registry"]["literal"]["legacy"]["phases"][1]["input"]["coverage"]
    scope = replay["case_directory_sha256"]

    def decode(channel, response, code, diagnostic=""):
        frame = {"schema": "agentcottage.broker-response-development.v1", "scope_sha256": scope,
                 "sequence": 1, "endpoint": "fixture-root", "reply": {**response, "origin_ref": "foreign-fixture-origin"}}
        proc = subprocess.run([binary, "validate-broker-response-development", "1", channel, "fixture-root",
                               "expected-fixture-origin", scope], input=(json.dumps(frame) + "\n").encode(),
                              capture_output=True, timeout=5)
        assert proc.returncode == code and proc.stderr.decode().strip() == diagnostic
        normalized = json.loads(proc.stdout) if code == 0 else None
        if code:
            assert not proc.stdout
        else:
            assert normalized == {"outcome": "origin_rejected", "stop": False,
                                  "route_reply": None, "registry_coverage": None}
        return {"exit": code, "normalized": normalized, "diagnostic": diagnostic}

    direct_decoder = {
        "registry_claim": decode("registry", {"status": "delivered_registry", "claim_json": json.dumps(claim)}, 0),
        "registry_empty": decode("registry", {"status": "empty"}, 0),
        "route_empty": decode("route", {"status": "empty"}, 2, "broker empty origin mismatch"),
        "route_receipt": decode("route", {"status": "delivered_route", "attachments": [],
                                          "receipt": {"owner": "schedule", "revision": 1,
                                                      "day": 80, "from": 1, "until": 20}},
                                2, "broker route origin mismatch"),
    }
    return {"scope": "registry_origin_public_development_review", "replay_sha256": sha(data),
            "original_controls_preserved": True, "registry_profiles": summary, "direct_decoder": direct_decoder}


def h3(binary, profile, log, output):
    output.mkdir()
    assert "intake_screen_counts_all_missing_and_stopped_work_and_can_withhold_its_bound ... ok" in log.read_text()
    assert "bounded_screen_preserves_pooled_denominator_and_adverse_observed_endpoints ... ok" in log.read_text()
    rows = {}
    for line in profile.read_text().splitlines():
        _, blocks, outcome, observed, radius, upper = line.split("\t")
        rows[int(blocks), outcome] = [float(value) for value in (observed, radius, upper)]
    assert len(rows) == 6
    modeled = {"time": (5 * 325 - 4 * 500, 9 * 1000, 5), "cost": (425 - 500, 2 * 1000, 1),
               "quality": (-1, 40, 20)}
    bounds = {}
    for blocks in (12, 60):
        bounds[blocks] = {}
        for name, (contrast, width, scale) in modeled.items():
            assigned = blocks
            denominator = scale * assigned
            center = contrast * blocks / denominator
            radius = math.sqrt(math.log(20) * blocks * width ** 2 / 2) / denominator
            upper = center + radius
            assert all(math.isclose(a, b, rel_tol=0, abs_tol=1e-9)
                       for a, b in zip((center, radius, upper), rows[blocks, name], strict=True))
            assert upper > 0
            bounds[blocks][name] = {"assigned_per_arm": assigned, "scaled_denominator": denominator,
                                    "width_per_block": width, "conditional_upper": round(upper, 9)}
    threshold = math.ceil(2 * math.log(20) / 0.05 ** 2)
    assert threshold == 2397
    pooled_radius = math.sqrt(math.log(20) * (60 ** 2 + 200 ** 2) / 2) / (5 * 10)
    assert math.isclose(pooled_radius, math.sqrt(math.log(20) / 2) * math.hypot(60, 200) / 50)

    plan = {"schema": "agentcottage.h3.feasibility-plan.v1", "cohort_id": "fixture-only",
            "assignment_seed": "", "seed_sha256": "0" * 64, "coordinator_id": "fixture",
            "roster_commitment_ref": "fixture", "assignment_commitment_ref": "fixture",
            "rules_ref": "fixture", "cost_basis_ref": "fixture", "currency": "USD", "blocks": [],
            "common_history": {"snapshot_sha256": "0" * 64, "scope_ref": "fixture", "cutoff_unix": 1,
                               "delivery_ref": "fixture"}}
    plan_path, obs_path = output / "synthetic-plan.json", output / "synthetic-observations.json"
    plan_path.write_text(json.dumps(plan))
    plan_pin = sha(plan_path.read_bytes())
    obs = {"schema": "agentcottage.h3.feasibility-observations.v1", "cohort_id": "fixture-only",
           "assignment_sha256": plan_pin, "evidence_kind": "development_fixture", "unblinding_ref": "fixture",
           "episodes": []}
    obs_path.write_text(json.dumps(obs))
    rejected = subprocess.run([binary, "screen-bounded-contrasts", plan_path, plan_pin,
                               obs_path, sha(obs_path.read_bytes())], timeout=5, capture_output=True)
    reason = "descriptive feasibility requires independently observed work episodes"
    assert rejected.returncode == 2 and not rejected.stdout and rejected.stderr.decode().strip() == reason
    return {"scope": "hypothetical_h3_hard_support_only", "bounds": bounds, "quality_crossing_for_this_fixture": threshold,
            "heterogeneous_example": {"observed_pooled_interval": [30 / 50, 39 / 50], "radius": pooled_radius},
            "missing_and_stopped_fixture_assertions_passed": True,
            "synthetic_intake_refusal": {"exit": rejected.returncode, "stdout_empty": True, "diagnostic": reason}}


if __name__ == "__main__":
    mode, *args = sys.argv[1:]
    check = {"origin": origin, "h3": h3}[mode]
    print(json.dumps(check(*(Path(arg).resolve() for arg in args)), indent=2, sort_keys=True))

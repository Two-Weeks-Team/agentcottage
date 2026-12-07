"""Check the archived paired boundary and verify variant-specific registry admission."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys


SELECT_81 = {"disposition": "select", "day": 81}
SELECT_80 = {"disposition": "select", "day": 80}


def check_replay(replay):
    ordinary = {}
    for name, case in replay["ordinary"].items():
        left, right = case["current"], case["frozen"]
        meter = left["meter"]
        assert meter == right["meter"]
        assert [item["sequence"] for item in meter] == list(range(1, len(meter) + 1))
        assert all(item["charged"] == 1 and item["channel"] == "route" for item in meter)
        if name in ("malformed", "wrong_origin", "unrecorded"):
            assert len(meter) == 1 and left["source"] is None and right["source"] is None
            assert left["modern"]["exit"] == 2 and right["legacy"]["error"] == "invalid broker reply"
        else:
            assert len(meter) == 4 and left["modern"]["exit"] == 0
            assert right["source"] == SELECT_81
            assert left["source"] == ({"disposition": "abstain_missing"} if name == "timeout" else SELECT_81)
        ordinary[name] = {"charged_per_arm": len(meter), "meter_outcome": meter[0]["outcome"],
                          "modern_source": left["source"], "frozen_source": right["source"]}
    assert set(ordinary) == {"complete", "empty", "timeout", "malformed", "wrong_origin", "unrecorded"}

    registry = {}
    for name, case in replay["registry"].items():
        meter = case["meter"]
        assert len(meter) == (1 if name == "literal" else 5)
        assert case["source"] == (SELECT_80 if name == "literal" else SELECT_81)
        assert meter[0]["channel"] == "registry" and meter[0]["charged"] == 1
        registry[name] = {"charged": len(meter), "meter_outcome": meter[0]["outcome"], "source": case["source"]}
    assert set(registry) == {"literal", "wrong_tick", "wrong_origin", "missing_revision"}
    assert registry["wrong_origin"]["meter_outcome"] == "origin_rejected"
    assert registry["missing_revision"]["meter_outcome"] == "unrepresentable"

    carrier = replay["empty_with_carried_proof"]
    terminal = carrier["modern"]["finished"]
    assert carrier["source"] == SELECT_80 and terminal["relied_on_proof"]
    assert len(carrier["meter"]) == 2 and carrier["meter"][1]["outcome"] == "empty"
    assert {check["witness"] for check in terminal["checks"] if check["verified"]} == {1, 2}
    return ordinary, registry


def decode_controls(binary, replay):
    scope = replay["case_directory_sha256"]
    command = [binary, "validate-broker-response-development", "1", "registry", "registry", "fixture-origin", scope]
    claim = replay["registry"]["literal"]["legacy"]["phases"][1]["input"]["coverage"]
    fields = {"schema": "agentcottage.broker-response-development.v1", "scope_sha256": scope,
              "sequence": 1, "endpoint": "registry"}
    cases = {
        "wrong_origin_claim": ({"status": "delivered_registry", "origin_ref": "different-origin",
                                "claim_json": json.dumps(claim)}, scope, 0, "origin_rejected"),
        "wrong_origin_empty": ({"status": "empty", "origin_ref": "different-origin"}, scope, 2,
                               "broker empty origin mismatch"),
        "matched_origin_empty": ({"status": "empty", "origin_ref": "fixture-origin"}, scope, 0, "empty"),
        "wrong_directory": ({"status": "empty", "origin_ref": "fixture-origin"}, "0" * 64, 2,
                            "broker reply does not match its dispatch"),
    }
    results = {}
    for name, (reply, frame_scope, code, outcome) in cases.items():
        data = (json.dumps({**fields, "scope_sha256": frame_scope, "reply": reply}, sort_keys=True) + "\n").encode()
        process = subprocess.run(command, input=data, capture_output=True, timeout=5)
        assert process.returncode == code, process.stderr
        if code:
            assert not process.stdout and process.stderr.decode().strip() == outcome
            normalized = None
        else:
            normalized = json.loads(process.stdout)
            assert not process.stderr and normalized == {"outcome": outcome, "stop": False,
                                                         "route_reply": None, "registry_coverage": None}
        results[name] = {"exit": code, "normalized": normalized,
                         "stderr": process.stderr.decode().strip(), "input_sha256": hashlib.sha256(data).hexdigest()}
    return results


def main():
    binary, raw = (Path(arg).resolve() for arg in sys.argv[1:])
    data = raw.read_bytes()
    replay = json.loads(data)
    ordinary, registry = check_replay(replay)
    print(json.dumps({"scope": "public_common_reply_boundary_independent_review",
                      "paired_tape_sha256": hashlib.sha256(data).hexdigest(), "ordinary": ordinary,
                      "registry": registry, "decoder_controls": decode_controls(binary, replay)},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

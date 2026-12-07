"""Generate signed full and partial H1 contact fixtures and exercise admission."""

import copy
import hashlib
import itertools
import json
import subprocess
import sys
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


ARMS = ("candidate", "schedule_broadcast", "frozen_r21", "independent_comparator")
REGISTRIES = ("complete", "intermittent", "unavailable")
ROLES = ("custodian", "launcher", "meter")
KEYS = {role: Ed25519PrivateKey.from_private_bytes(bytes([index]) * 32)
        for index, role in enumerate(ROLES, 11)}


def encode(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def pin(value):
    return digest(encode(value))


def directory():
    def roots(prefix, widths):
        return [{"id": f"public-{prefix}-{index}", "routes": width,
                 "schedule_endpoints": [f"{prefix}-{index}-route-{route}" for route in range(width)]}
                for index, width in enumerate(widths)]
    plan = {"schema": "agentcottage.h1.crossed-plan.v1", "cohort": "public-signed-meter-fixture",
            "ordinary": roots("ordinary", (1, 1, 2, 2)), "closure": roots("closure", (3, 3, 4, 4)),
            "stale_or_conflict": roots("held", (1, 1, 2, 2)),
            "intermittent_roots": ["public-closure-1", "public-closure-2"]}
    oracle = {"schema": "agentcottage.h1.crossed-oracle.v1", "plan_sha256": pin(plan),
              "rows": [{"root": root["id"], "target": "fixture-target", "grant": "granted",
                        "source": {"disposition": "hold_conflict"} if "held" in root["id"]
                        else {"disposition": "select", "day": 80}}
                       for root in plan["ordinary"] + plan["closure"] + plan["stale_or_conflict"]]}
    return plan, oracle


def captured(plan, oracle, profiles, *, gaps=False, meter_version=1):
    roots = plan["ordinary"] + plan["closure"] + plan["stale_or_conflict"]
    labels = {row["root"]: row["source"] for row in oracle["rows"]}
    runs = {"schema": "agentcottage.h1.crossed-development-runs.v1", "plan_sha256": pin(plan), "cells": []}
    evidence = {"schema": f"agentcottage.h1.physical-cost-capture-development.v{meter_version}",
                "assignments": [], "launches": [], "meter": [], "allocation_pins": []}
    for registry, erasure, mask in profiles:
        key = {"registry": registry, "erased_witness": erasure, "mask": mask}
        name = f"relay-{mask:04b}-erased-{erasure}-{registry}"
        cell = {"key": key, "policy": {"schema": "agentcottage.h1.policy-requests.v1", "profile": name,
                                      "arms": list(ARMS), "roots": list(labels), "rows": []},
                "meter": {"schema": "agentcottage.h1.transport-meter.v1", "profile": name,
                          "evidence": "development_fixture", "capture_ref": f"fixture-capture-{name}", "requests": []},
                "allocation": {"schema": "agentcottage.h1.request-allocation.v1", "profile": name,
                               "rows": [], "zero_incremental_proof": []}, "outcomes": []}
        runs["cells"].append(cell)
        for arm, root in itertools.product(ARMS, roots):
            root_id = root["id"]
            run = f"{name}.{arm}.{root_id}"
            scope_pin = pin(root)
            evidence["assignments"].append({"key": key, "arm": arm, "root": root_id, "run": run,
                                            "directory_sha256": scope_pin})
            contacts = []

            def dispatch(kind, endpoint, phase, operation, sequence, *, count=1, outcome="delivered", retry=None):
                index = len(evidence["launches"]) + 1
                attempt = f"fixture-dispatch-{index}"
                nonce = f"{index:064x}"
                channel = "route" if kind == "schedule" else "registry"
                request = encode({"schema": "agentcottage.broker-request-development.v1", "scope_sha256": scope_pin,
                                  "sequence": sequence, "nonce": nonce, "channel": channel, "endpoint": endpoint}).decode()
                event = {"id": attempt, "kind": kind, "endpoint": endpoint, "payer": arm, "root": root_id,
                         "operation": operation, "attempt": count, "phase": phase,
                         "outcome": outcome, "authorization": "current"}
                evidence["launches"].append({"id": attempt, "run": run, "phase": phase, "kind": kind,
                                             "operation": operation, "retry_of": retry, "request_json": request})
                evidence["meter"].append({"event": event, "channel": channel, "units": 1, "nonce": nonce,
                                           "request_sha256": digest(request.encode())})
                if meter_version == 2:
                    evidence["meter"][-1]["run"] = run
                cell["meter"]["requests"].append(dict(event))
                cell["allocation"]["rows"].append({"request_id": attempt, "beneficiaries": [arm]})
                if kind == "schedule":
                    contacts.append({"id": attempt, "endpoint": endpoint, "kind": kind})
                return attempt

            if gaps and mask == 0 and arm == "candidate" and root_id == "public-closure-0":
                first = dispatch("acquire", "registry-fixture", "before_episode", "proof-fetch", 1, outcome="timeout")
                dispatch("acquire", "registry-fixture", "before_episode", "proof-fetch", 2, count=2, retry=first)
            schedules = root["schedule_endpoints"]
            if arm == "candidate" and root in plan["closure"]:
                schedules = schedules[:1 + int(bool(mask & (1 << plan["closure"].index(root))))]
            for sequence, endpoint in enumerate(schedules, 1):
                gap = gaps and mask == 1 and arm == "candidate" and root_id == "public-ordinary-0" and sequence == 1
                dispatch("schedule", endpoint, "during_episode", "inquiry", sequence,
                         outcome="unrecorded" if gap else "delivered")
            cell["policy"]["rows"].append({"arm": arm, "root": root_id, "relied_on_proof": False, "attempts": contacts})
            cell["outcomes"].append({"arm": arm, "root": root_id, "source": labels[root_id],
                                     "grant": "granted", "started": False, "written": None})
        evidence["allocation_pins"].append({"key": key, "sha256": pin(cell["allocation"])})
    return runs, evidence


def move_same_root_preparations(runs, evidence):
    moved_runs, moved_evidence = copy.deepcopy((runs, evidence))
    first, second = moved_runs["cells"]
    preparations = [row for row in first["meter"]["requests"] if row["phase"] == "before_episode"]
    ids = {row["id"] for row in preparations}
    previous_run = next(launch["run"] for launch in moved_evidence["launches"] if launch["id"] in ids)
    assignment = next(row for row in moved_evidence["assignments"] if row["run"] == previous_run)
    destination = next(row["run"] for row in moved_evidence["assignments"]
                       if row["key"] == second["key"] and row["arm"] == assignment["arm"]
                       and row["root"] == assignment["root"])
    for launch in moved_evidence["launches"]:
        if launch["id"] in ids:
            launch["run"] = destination
    first["meter"]["requests"] = [row for row in first["meter"]["requests"] if row["id"] not in ids]
    second["meter"]["requests"] = preparations + second["meter"]["requests"]
    allocations = [row for row in first["allocation"]["rows"] if row["request_id"] in ids]
    first["allocation"]["rows"] = [row for row in first["allocation"]["rows"] if row["request_id"] not in ids]
    second["allocation"]["rows"] = allocations + second["allocation"]["rows"]
    for commitment, cell in zip(moved_evidence["allocation_pins"], moved_runs["cells"]):
        commitment["sha256"] = pin(cell["allocation"])
    return moved_runs, moved_evidence


def remove_costs(cell, evidence, removed_ids):
    cell["meter"]["requests"] = [row for row in cell["meter"]["requests"] if row["id"] not in removed_ids]
    cell["allocation"]["rows"] = [row for row in cell["allocation"]["rows"] if row["request_id"] not in removed_ids]
    evidence["launches"] = [row for row in evidence["launches"] if row["id"] not in removed_ids]
    evidence["meter"] = [row for row in evidence["meter"] if row["event"]["id"] not in removed_ids]
    row = next(row for row in evidence["allocation_pins"] if row["key"] == cell["key"])
    row["sha256"] = pin(cell["allocation"])


def without_assignment(runs, evidence, cell_index, predicate):
    smaller_runs, smaller_evidence = copy.deepcopy((runs, evidence))
    cell = smaller_runs["cells"][cell_index]
    removed = {(row["root"], row["arm"]) for row in cell["policy"]["rows"] if predicate(row)}
    cell["policy"]["rows"] = [row for row in cell["policy"]["rows"] if (row["root"], row["arm"]) not in removed]
    cell["outcomes"] = [row for row in cell["outcomes"] if (row["root"], row["arm"]) not in removed]
    removed_ids = {row["id"] for row in cell["meter"]["requests"] if (row["root"], row["payer"]) in removed}
    remove_costs(cell, smaller_evidence, removed_ids)
    smaller_evidence["assignments"] = [row for row in smaller_evidence["assignments"]
                                       if row["key"] != cell["key"] or (row["root"], row["arm"]) not in removed]
    return smaller_runs, smaller_evidence


def main(meter_version=1, check_run_binding=False):
    binary, out = (Path(arg).resolve() for arg in sys.argv[1:])
    out.mkdir(parents=True)
    plan, oracle = directory()
    roster = {"schema": "agentcottage.h1.physical-cost-roster-development.v1", "plan_sha256": pin(plan),
              "oracle_sha256": pin(oracle), "attempt_nonce": "de" * 32,
              **{role: {"actor_ref": "public-cost-" + role,
                        "public_key_hex": KEYS[role].public_key().public_bytes_raw().hex()} for role in ROLES}}

    def invoke(name, runs, evidence, expected, *, reason=None, key_substitution=False, retain=True):
        directory = out / name
        directory.mkdir()
        binding = {"domain": f"agentcottage.h1.physical-cost-signature.v{meter_version}", "plan_sha256": pin(plan),
                   "roster_sha256": pin(roster), "broker_cell_sha256": pin(runs)}
        meter_and_allocations = {"meter": evidence["meter"], "allocation_pins": evidence["allocation_pins"]}
        signatures = {}
        for role, value in zip(ROLES, (evidence["assignments"], evidence["launches"], meter_and_allocations)):
            key = KEYS["launcher" if key_substitution and role == "meter" else role]
            statement = {**binding, "role": role, "item_sha256": pin(value)}
            signatures[role] = key.sign(encode(statement)).hex()
        signed = {**evidence, "signatures": signatures}
        document_pins = {}
        args = [str(binary), "score-h1-crossed-authenticated-costs-development"]
        for label, value in (("plan", plan), ("oracle", oracle), ("runs", runs), ("roster", roster), ("evidence", signed)):
            path = directory / (label + ".json")
            data = encode(value)
            path.write_bytes(data)
            document_pins[label] = digest(data)
            args.extend((str(path), document_pins[label]))
        result = subprocess.run(args, capture_output=True, timeout=25, check=False)
        (directory / "stdout.json").write_bytes(result.stdout)
        (directory / "stderr.log").write_bytes(result.stderr)
        (directory / "exit.txt").write_text(f"{result.returncode}\n")
        (directory / "input-pins.json").write_bytes(encode(document_pins) + b"\n")
        assert result.returncode == expected, (name, result.returncode, result.stderr[:250])
        if not retain:
            for label in ("runs", "evidence"):
                (directory / (label + ".json")).unlink()
        if reason:
            assert not result.stdout and reason in result.stderr.decode(), (name, result.stderr)
            return {"exit": expected, "error": result.stderr.decode().strip()}
        assert not result.stderr
        output = json.loads(result.stdout)
        assert output["schema"] == f"agentcottage.h1.authenticated-crossed-development-score.v{meter_version}"
        return output

    full_runs, full_evidence = captured(plan, oracle, itertools.product(REGISTRIES, (1, 2, 3), range(16)),
                                        meter_version=meter_version)
    full = invoke("full-grid", full_runs, full_evidence, 0, retain=False)
    assert full["report"]["primary_passed"] == 99
    assert len(full["report"]["cells"]) == 144
    assert full["physical_attempts"] == len(full_evidence["meter"])

    runs, evidence = captured(plan, oracle, [("complete", 1, 0), ("complete", 1, 1)], gaps=True,
                              meter_version=meter_version)
    partial = invoke("partial-and-gap", runs, evidence, 1)
    passed, gap = partial["report"]["cells"][:2]
    assert passed["disposition"] == "passed" and passed["arms"]["candidate"]["charged"] == 18
    assert gap["disposition"] == "inconclusive" and gap["arms"]["candidate"]["charged"] == 17
    assert partial["report"]["primary_inconclusive"] == 98 and partial["physical_attempts"] == len(evidence["meter"])

    missing = copy.deepcopy(evidence)
    missing["meter"].pop()
    phantom = copy.deepcopy(evidence)
    extra = copy.deepcopy(phantom["meter"][0]); extra["event"]["id"] = "phantom-meter"
    phantom["meter"].append(extra)
    reused = copy.deepcopy(evidence)
    req = json.loads(reused["launches"][1]["request_json"])
    req["nonce"] = reused["meter"][0]["nonce"]
    reused["launches"][1]["request_json"] = encode(req).decode()
    reused["meter"][1].update(nonce=req["nonce"], request_sha256=pin(req))
    foreign = copy.deepcopy(evidence)
    foreign["assignments"][0]["root"] = "foreign-root"
    wrong_units = copy.deepcopy(evidence)
    wrong_units["meter"][0]["units"] = 0
    wrong_payer = copy.deepcopy(evidence)
    wrong_payer["meter"][0]["event"]["payer"] = "frozen_r21"
    invalid_retry = copy.deepcopy(evidence)
    retry = next(attempt for attempt in invalid_retry["launches"] if attempt["retry_of"] is not None)
    retry["retry_of"] = invalid_retry["launches"][0]["id"]
    sequence_gap = copy.deepcopy(evidence)
    first_request = json.loads(sequence_gap["launches"][0]["request_json"])
    first_request["sequence"] = 2
    sequence_gap["launches"][0]["request_json"] = encode(first_request).decode()
    sequence_gap["meter"][0]["request_sha256"] = pin(first_request)
    changed_meter = copy.deepcopy(runs)
    changed_meter["cells"][0]["meter"]["requests"][0]["authorization"] = "denied"
    changed_allocation = copy.deepcopy(runs)
    changed_allocation["cells"][0]["allocation"]["rows"][0]["beneficiaries"].append("frozen_r21")
    refusals = {name: invoke(name, submission, capture, 2, reason=reason) for name, submission, capture, reason in (
        ("missing-meter", runs, missing, "one independently metered charge"),
        ("phantom-meter", runs, phantom, "one independently metered charge"),
        ("reused-nonce", runs, reused, "reused request or nonce"),
        ("foreign-assignment", runs, foreign, "custody assignment"),
        ("wrong-units", runs, wrong_units, "exactly one charge"),
        ("wrong-payer", runs, wrong_payer, "meter binding disagrees"),
        ("foreign-retry", runs, invalid_retry, "ineligible physical retry predecessor"),
        ("sequence-gap", runs, sequence_gap, "meter binding disagrees"),
        ("changed-meter", changed_meter, evidence, "submitted H1 cost rows disagree"),
        ("changed-allocation", changed_allocation, evidence, "allocation commitment"),
    )}
    refusals["foreign-key"] = invoke("foreign-key", runs, evidence, 2, reason="meter signature failed", key_substitution=True)
    if check_run_binding:
        moved_runs, moved_evidence = move_same_root_preparations(runs, evidence)
        refusals["relocated-preparation"] = invoke("relocated-preparation", moved_runs, moved_evidence,
                                                    2, reason="independent meter run disagrees")
        changed_run = copy.deepcopy(evidence)
        changed_run["meter"][0]["run"] = evidence["assignments"][-1]["run"]
        refusals["edited-meter-run"] = invoke("edited-meter-run", runs, changed_run, 2,
                                              reason="independent meter run disagrees")
    admission_controls = {}
    if meter_version == 2:
        incomplete, corresponding = without_assignment(
            runs, evidence, 0, lambda row: row["arm"] == "candidate" and row["root"] == "public-ordinary-0")
        refusals["short-policy-matrix"] = invoke("short-policy-matrix", incomplete, corresponding, 2,
                                                  reason="complete root and arm matrix")
        malformed = copy.deepcopy(runs)
        malformed_evidence = copy.deepcopy(evidence)
        malformed["cells"][0]["allocation"]["rows"][0]["beneficiaries"] = ["frozen_r21"]
        malformed_evidence["allocation_pins"][0]["sha256"] = pin(malformed["cells"][0]["allocation"])
        refusals["omitted-cost-payer"] = invoke("omitted-cost-payer", malformed, malformed_evidence, 2,
                                                reason="allocation omits the request payer")
        unobserved = copy.deepcopy(runs)
        outcomes = unobserved["cells"][1]["outcomes"]
        unobserved["cells"][1]["outcomes"] = [row for row in outcomes
            if (row["arm"], row["root"]) != ("candidate", "public-ordinary-0")]
        no_terminal = invoke("unrecorded-without-terminal", unobserved, evidence, 1)["report"]["cells"][1]
        assert no_terminal["disposition"] == "inconclusive" and no_terminal["compared"] == []
        assert no_terminal["arms"]["candidate"]["charged"] == 17
        assert no_terminal["arms"]["candidate"]["source_unresolved_ids"] == ["public-ordinary-0"]
        admission_controls["unrecorded-without-terminal"] = 17

        stopped, stops = copy.deepcopy((runs, evidence))
        cell = stopped["cells"][1]
        pair = ("schedule_broadcast", "public-closure-0")
        policy = next(row for row in cell["policy"]["rows"] if (row["arm"], row["root"]) == pair)
        first, *rest = policy["attempts"]
        policy["attempts"] = [first]
        remove_costs(cell, stops, {contact["id"] for contact in rest})
        next(row for row in cell["meter"]["requests"] if row["id"] == first["id"])["outcome"] = "unrecorded"
        next(row for row in stops["meter"] if row["event"]["id"] == first["id"])["event"]["outcome"] = "unrecorded"
        cell["outcomes"] = [row for row in cell["outcomes"] if (row["arm"], row["root"]) != pair]
        stopped_cell = invoke("stopped-broadcast", stopped, stops, 1)["report"]["cells"][1]
        assert stopped_cell["disposition"] == "inconclusive" and stopped_cell["compared"] == []
        assert stopped_cell["arms"]["schedule_broadcast"]["charged"] == 24
        assert stopped_cell["arms"]["schedule_broadcast"]["source_unresolved_ids"] == ["public-closure-0"]
        admission_controls["stopped-broadcast"] = 24

        three, partial_capture = without_assignment(runs, evidence, 0, lambda row: row["arm"] == "independent_comparator")
        three["cells"][0]["policy"]["arms"].remove("independent_comparator")
        three_cell = invoke("comparator-unavailable", three, partial_capture, 1)["report"]["cells"][0]
        assert three_cell["disposition"] == "inconclusive" and len(three_cell["arms"]) == 3
        assert three_cell["reason"] == "independently operated comparator missing"
        admission_controls["comparator-unavailable"] = 3

        reordered = {**evidence, "meter": list(reversed(evidence["meter"]))}
        ordered_row_report = invoke("reordered-meter-index", runs, reordered, 1)["report"]
        assert ordered_row_report == partial["report"]
        admission_controls["reordered-meter-index"] = True
    summary = {"full_profiles": 144, "full_primary_passed": 99, "full_attempts": full["physical_attempts"],
               "partial_attempts": partial["physical_attempts"], "partial_primary_inconclusive": 98,
               "charged_preparation_retry": 2, "refusals": refusals}
    if admission_controls:
        summary["coverage_controls"] = admission_controls
    (out / "summary.json").write_bytes(encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

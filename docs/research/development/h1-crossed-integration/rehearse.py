"""Reconcile archived stream dispatches with frozen R2.1 local projections."""

import copy
import hashlib
import importlib.util
import json
import sys
import tarfile
from pathlib import Path

ARCHIVE = Path("docs/research/development/h1-stream-ledger/first.tar.gz")
ARCHIVE_PIN = "b8e9c71976330654187290cf75ce21f9dbdfcc0eefa014ce1bb6ffdd12f22a64"
BRIDGE_PIN = "c5a959ecf2d45f0e7468644a724823a67c9937cf70f306263dadc6e92f4e2dbe"
FROZEN_PIN = "9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83"
STATES = ("complete", "intermittent", "unavailable")
ARMS = ("candidate", "schedule_broadcast", "frozen_r21")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encoded(data):
    return (json.dumps(data, sort_keys=True, separators=(",", ":")) + "\n").encode("utf-8")


def write(out, filename, value):
    raw = encoded(value)
    (out / filename).write_bytes(raw)
    return digest(raw)


def archive_reads():
    assert digest(ARCHIVE.read_bytes()) == ARCHIVE_PIN, "metered capture digest differs from the evidence pin"
    captured = {}
    with tarfile.open(ARCHIVE, "r:gz") as bundle:
        cohort = json.load(bundle.extractfile("role-1/inputs.json"))["cohort"]
        for role in range(1, 4):
            assert json.load(bundle.extractfile(f"role-{role}/inputs.json"))["cohort"] == cohort
            for line in bundle.extractfile(f"role-{role}/captures.jsonl"):
                item = json.loads(line)
                if item["mask"] is not None:
                    captured[role, item["mask"]] = item["sessions"]
    assert set(captured) == {(role, mask) for role in range(1, 4) for mask in range(16)}
    return cohort, captured


def root_plan(cohort):
    groups = {"ordinary": [], "complete_closure": [], "stale_conflict": []}
    for case, _ in cohort:
        routes = [route["id"] for route in case["routes"]]
        groups[case["stratum"]].append(
            {"id": case["root"], "routes": len(routes), "schedule_endpoints": routes}
        )
    closure = groups["complete_closure"]
    return {
        "schema": "agentcottage.h1.crossed-plan.v1",
        "cohort": "public-metered-three-arm-cross",
        "ordinary": groups["ordinary"],
        "closure": closure,
        "stale_or_conflict": groups["stale_conflict"],
        "intermittent_roots": [closure[1]["id"], closure[2]["id"]],
    }


def projections(binary, source, plan, cohort):
    assert digest(binary.read_bytes()) == FROZEN_PIN
    assert digest(source.read_bytes()) == BRIDGE_PIN
    spec = importlib.util.spec_from_file_location("reviewed_r21_bridge", source)
    bridge = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(bridge)
    results = {}
    for state in STATES:
        eligible = {
            "complete": {root["id"] for root in plan["closure"]},
            "intermittent": set(plan["intermittent_roots"]),
            "unavailable": set(),
        }[state]
        results[state] = {}
        for case, source_expected in cohort:
            directory = copy.deepcopy(case)
            for field in ("coverage", "observer_fault", "false_claim_day"):
                del directory[field]
            route_replies = {route["id"]: route.pop("receipt") for route in directory["routes"]}
            proof = {
                "case_id": case["id"], "tick": case["tick"], "revision": case["local"]["revision"],
                "day": case["local"]["day"], "route_ids": list(route_replies),
            }

            def dispatch(kind, endpoint):
                if kind == "registry":
                    assert endpoint == "registry" and case["registry_granted"]
                    if case["root"] in eligible:
                        return {"status": "delivered", "body": proof}
                    return {"status": "timeout"}
                assert kind == "schedule"
                return {"status": "delivered", "body": route_replies[endpoint]}

            observed = bridge.project(binary, directory, "selective", dispatch)
            assert observed["error"] is None
            inquiry = observed["inquiry"]
            assert inquiry["grant"] == "granted" and inquiry["source"] == source_expected
            assert inquiry["registry_lookups"] == int(case["local_closure"])
            expected_routes = [] if case["root"] in eligible else list(route_replies)
            assert inquiry["attempts"] == expected_routes
            assert [(request["kind"], request["outcome"]) for request in observed["requests"]
                    if request["kind"] == "registry"] == (
                [("registry", "delivered" if case["root"] in eligible else "timeout")]
                if case["local_closure"] else []
            )
            results[state][case["root"]] = observed
    return results


def reconciled_cell(state, role, mask, plan, paired, frozen):
    profile = f"relay-{mask:04b}-erased-{role}-{state}"
    roots = [item["id"] for key in ("ordinary", "closure", "stale_or_conflict") for item in plan[key]]
    policy = {"schema": "agentcottage.h1.policy-requests.v1", "profile": profile,
              "arms": ARMS, "roots": roots, "rows": []}
    meter = {"schema": "agentcottage.h1.transport-meter.v1", "profile": profile,
             "evidence": "development_fixture",
             "capture_ref": "pinned-stream-capture-and-frozen-r21-projection", "requests": []}
    allocation = {"schema": "agentcottage.h1.request-allocation.v1", "profile": profile, "rows": [],
                  "zero_incremental_proof": [{
                      "arm": "candidate", "inventory_ref": "fixture-already-issued-public-proofs",
                      "equivalent_access_ref": "fixture-both-arms-share-pinned-snapshot",
                  }]}
    observations = []

    def add(arm, root, policy_order, observed_replies, trace, circulated_proof):
        policy["rows"].append({
            "arm": arm, "root": root, "relied_on_proof": circulated_proof,
            "attempts": [
                {"id": f"{root}/{arm}/{ordinal}", "kind": kind, "endpoint": endpoint}
                for ordinal, (kind, endpoint) in enumerate(policy_order, 1)
            ],
        })
        for item in observed_replies:
            request_id = f"{root}/{arm}/{item['sequence']}"
            meter["requests"].append({
                "id": request_id, "kind": item["kind"], "endpoint": item["endpoint"],
                "payer": arm, "root": root, "operation": "fixed-case-query",
                "attempt": 1, "phase": "during_episode", "outcome": item["outcome"],
                "authorization": "current",
            })
            allocation["rows"].append({"request_id": request_id, "beneficiaries": [arm]})
        observations.append({
            "arm": arm, "root": root, "source": trace["source"], "grant": trace["grant"],
            "started": False, "written": None,
        })

    assert len(paired) == 24 and {(item["root"], item["arm"]) for item in paired} == {
        (root, arm) for root in roots for arm in ARMS[:2]
    }
    for item in paired:
        trace = item["trace"]
        terminal = trace["finished"]
        assert trace["exit"] == 0 and terminal["case_id"] == item["root"] and not terminal["unavailable"]
        calls = [{"sequence": request["sequence"], "kind": "schedule", "endpoint": request["route"],
                  "outcome": "delivered"} for request in trace["contacts"]]
        add(item["arm"], item["root"], [("schedule", route) for route in terminal["attempts"]],
            calls, terminal, terminal["relied_on_proof"])
    for root in roots:
        observed = frozen[root]
        inquiry = observed["inquiry"]
        planned = [("registry", "registry")] * inquiry["registry_lookups"]
        planned.extend(("schedule", route) for route in inquiry["attempts"])
        add("frozen_r21", root, planned, observed["requests"], inquiry, False)
    return {
        "key": {"mask": mask, "erased_witness": role, "registry": state},
        "policy": policy, "meter": meter, "allocation": allocation, "outcomes": observations,
    }


def main():
    binary, bridge, out = map(Path, sys.argv[1:])
    out.mkdir(parents=True, exist_ok=True)
    cohort, captured = archive_reads()
    plan = root_plan(cohort)
    plan_hash = write(out, "plan.json", plan)
    write(out, "oracle.json", {
        "schema": "agentcottage.h1.crossed-oracle.v1", "plan_sha256": plan_hash,
        "rows": [{"root": case["root"], "target": case["target"], "source": source, "grant": "granted"}
                 for case, source in cohort],
    })
    frozen = projections(binary, bridge, plan, cohort)
    write(out, "frozen.json", {
        "release_sha256": FROZEN_PIN, "bridge_sha256": BRIDGE_PIN, "paired_capture_sha256": ARCHIVE_PIN,
        "registry_conditions": frozen,
    })
    write(out, "runs.json", {
        "schema": "agentcottage.h1.crossed-development-runs.v1", "plan_sha256": plan_hash, "cells": [
            reconciled_cell(state, role, mask, plan, captured[role, mask], frozen[state])
            for state in STATES for role in range(1, 4) for mask in range(16)
        ],
    })


if __name__ == "__main__":
    main()

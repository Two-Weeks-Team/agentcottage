"""Reconcile each cost row with observed local dispatch and assigned fixture charges."""

from collections import Counter
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import subprocess
import sys


ARMS = ("candidate", "schedule_broadcast")


def encode(value):
    return (json.dumps(value, separators=(",", ":"), ensure_ascii=False) + "\n").encode()


def pin(data):
    return hashlib.sha256(data).hexdigest()


def ledger_inputs(capture, cohort, profile, upstream):
    roots = {case["root"]: (case, oracle) for case, oracle in cohort}
    policy = {"schema": "agentcottage.h1.policy-requests.v1", "profile": profile,
              "arms": ARMS, "roots": list(roots), "rows": []}
    meter = {"schema": "agentcottage.h1.transport-meter.v1", "profile": profile,
             "evidence": "development_fixture", "capture_ref": "local-observed-dispatch-and-assigned-upstream",
             "requests": list(upstream)}
    for session in capture["sessions"]:
        root, arm, trace = (session[key] for key in ("root", "arm", "trace"))
        expected_case, expected_source = roots[root]
        terminal = trace["finished"]
        assert trace["exit"] == 0 and not trace["stderr"] and "missing_reply_routes" not in trace
        assert terminal["source"] == session["oracle"] == expected_source
        assert terminal["grant"] == "granted" and terminal["case_id"] == expected_case["id"]
        assert not terminal["unavailable"]
        contacts = trace["contacts"]
        assert [contact["route"] for contact in contacts] == terminal["attempts"]
        assert [contact["sequence"] for contact in contacts] == list(range(1, len(contacts) + 1))
        attempts = []
        for contact in contacts:
            number, endpoint = contact["sequence"], contact["route"]
            attempt = {"id": f"{root}/{arm}/{number}", "kind": "schedule", "endpoint": endpoint}
            attempts.append(attempt)
            meter["requests"].append({**attempt, "payer": arm, "root": root,
                                       "operation": "fixture-schedule-query", "attempt": 1,
                                       "phase": "during_episode", "outcome": "delivered",
                                       "authorization": "current"})
        policy["rows"].append({"arm": arm, "root": root, "relied_on_proof": terminal["relied_on_proof"],
                               "attempts": attempts})
    assert Counter((row["root"], row["arm"]) for row in policy["rows"]) == {
        (root, arm): 1 for root in roots for arm in ARMS
    }
    allocation = {"schema": "agentcottage.h1.request-allocation.v1", "profile": profile,
                  "rows": [{"request_id": row["id"], "beneficiaries": [row["payer"]]}
                           for row in meter["requests"]],
                  "zero_incremental_proof": [] if upstream else [{
                      "arm": "candidate", "inventory_ref": "fixture-already-issued-public-proofs",
                      "equivalent_access_ref": "fixture-both-arms-share-pinned-snapshot",
                  }]}
    assert len({event["id"] for event in meter["requests"]}) == len(meter["requests"])
    return policy, meter, allocation


def run_audit(binary, output, label, inputs):
    command = [binary, "audit-h1-ledger"]
    for key, value in zip(("policy", "meter", "allocation"), inputs, strict=True):
        data = encode(value)
        path = output / f"{label}-{key}.json"
        path.write_bytes(data)
        command.extend((path, pin(data)))
    return subprocess.run(command, capture_output=True, timeout=5)


def main():
    replay, binary, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    passing = Counter()
    observed = Counter()
    cost_rows = Counter()
    refusals = {}
    for role in range(1, 4):
        directory = replay / f"role-{role}"
        fixture = json.loads((directory / "inputs.json").read_bytes())
        assert fixture["upstream"]["scope"] == "assigned_synthetic_pre_episode_contacts"
        upstream = fixture["upstream"]["requests"]
        assert [event["outcome"] for event in upstream] == ["timeout", "delivered", "delivered"]
        captures = {row["mask"]: row for row in map(json.loads, (directory / "captures.jsonl").open())}
        assert captures.keys() == {None, *range(16)}
        for capture in captures.values():
            assert len(capture["sessions"]) == 24
            observed["cells"] += 1
            observed["sessions"] += len(capture["sessions"])
            observed["dispatches"] += sum(len(entry["trace"]["contacts"]) for entry in capture["sessions"])
        keys = set()
        for row in map(json.loads, (directory / "profile.jsonl").open()):
            extra = row["extra"]
            mask = None if row["profile"] == "no-proof" else int(row["profile"], 2)
            keys.add((mask, extra))
            audit = row["audit"]
            profile = f"role-{role}-{row['profile']}-extra-{extra}"
            inputs = ledger_inputs(captures[mask], fixture["cohort"], profile, upstream[:extra])
            for key, value in zip(("policy", "meter", "allocation"), inputs, strict=True):
                assert pin(encode(value)) == audit[f"{key}_sha256"]
            counts = Counter(event["payer"] for event in inputs[1]["requests"])
            assert counts["schedule_broadcast"] == row["broadcast"] == 26
            assert counts["candidate"] == row["candidate"] == (26 if mask is None else 16 + mask.bit_count()) + extra
            assert audit["report"]["physical_contacts"] == sum(counts.values())
            assert audit["report"]["arms"]["candidate"]["standalone_pre_episode_contacts"] == extra
            assert row["candidate_source_exact"] == row["broadcast_source_exact"] == 12
            qualifies = (counts["schedule_broadcast"] - counts["candidate"]) * 10 >= counts["schedule_broadcast"] * 3
            assert qualifies == row["margin"] == audit["report"]["candidate_contact_margin_met"]
            cost_rows[extra] += 1
            passing[extra] += qualifies
            if role == 1 and mask == 0 and extra == 2:
                good = run_audit(binary, output, "baseline", inputs)
                assert good.returncode == 0 and not good.stderr and json.loads(good.stdout) == audit
                policy, meter, allocation = deepcopy(inputs)
                index = next(i for i, event in enumerate(meter["requests"]) if event["phase"] == "during_episode")
                dropped = meter["requests"].pop(index)
                tests = {"missing_transport": (policy, meter, allocation)}
                policy, meter, allocation = deepcopy(inputs)
                allocation["rows"] = [row for row in allocation["rows"] if row["request_id"] != "prepare-acquire-2"]
                tests["missing_retry_allocation"] = (policy, meter, allocation)
                for label, changed in tests.items():
                    result = run_audit(binary, output, label, changed)
                    assert result.returncode == 2 and not result.stdout
                    refusals[label] = {"exit": result.returncode, "error": result.stderr.decode().strip(),
                                       "stdout_empty": True}
                    expected = json.loads((directory / "probes.json").read_bytes())[label]
                    assert expected == {"exit": result.returncode, "error": refusals[label]["error"]}
                assert dropped["phase"] == "during_episode"
        assert keys == {(mask, extra) for mask in captures for extra in range(4)}
    assert observed["cells"] == 51 and observed["sessions"] == 1224
    assert [cost_rows[extra] for extra in range(4)] == [51] * 4
    assert [passing[extra] for extra in range(4)] == [33, 15, 3, 0]
    result = {"scope": "public_development_local_dispatch_and_assigned_cost_review", "observed": dict(observed),
              "rows": sum(cost_rows.values()), "passes": sum(passing.values()),
              "failures": sum(cost_rows.values()) - sum(passing.values()),
              "by_cost": [{"cost": extra, "rows": cost_rows[extra], "passed": passing[extra]} for extra in range(4)],
              "positive_ledger_exit": 0, "refusals": refusals}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

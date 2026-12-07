"""Recount the public H1 fixture without the policy, fixture oracle or renderer."""

import json
from collections import Counter, defaultdict
from pathlib import Path
import sys


ARMS = ("candidate", "schedule_broadcast")
CONDITIONS = ("available", "absent", "cross_root")


def rows(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def source_from_all_receipts(case):
    # This fixture has only delivered, authorized schedule routes and local receipts.
    assert all(r["scope"] == "schedule" and r["granted"] and r["reachable"] for r in case["routes"])
    receipts = [case["local"], *(route["receipt"] for route in case["routes"])]
    valid = [r for r in receipts if r["owner"] == "schedule" and r["from"] <= case["tick"] < r["until"]]
    latest = max(r["revision"] for r in valid)
    days = {r["day"] for r in valid if r["revision"] == latest}
    if len(days) != 1:
        return {"disposition": "hold_conflict"}
    return {"disposition": "select", "day": days.pop()}


def inspect_cell(cell, cases, closure_roots, truth, witness_roles):
    captured = {(session["root"], session["arm"]): session for session in cell["sessions"]}
    assert len(captured) == len(cell["sessions"]) == 24
    counts = Counter()
    disclosures = {}
    for root, case in cases.items():
        candidate, broadcast = (captured[root, arm] for arm in ARMS)
        assert candidate["pins"] == broadcast["pins"] and len(candidate["pins"]) == 3
        assert candidate["replies_sha256"] == broadcast["replies_sha256"]
        disclosures[root] = (candidate["pins"][:2], candidate["replies_sha256"])
        routes = [route["id"] for route in case["routes"]]
        preloaded = cell["preload"]
        preassigned = root == closure_roots[0]
        expected_candidate = routes
        if root in closure_roots:
            loss_bit = 1 << closure_roots.index(root)
            expected_candidate = routes[:1 + bool(cell["mask"] & loss_bit)]
        if preassigned and preloaded == "available":
            expected_candidate = []
        for session, expected in ((candidate, expected_candidate), (broadcast, routes)):
            trace = session["trace"]
            final = trace["finished"]
            assert trace["exit"] == 0 and trace["stderr"] == ""
            assert final["case_id"] == case["id"] and final["grant"] == "granted"
            assert not final["unavailable"] and final["source"] == truth[root] == session["oracle"]
            assert trace["contacts"] == [
                {"sequence": index, "route": route} for index, route in enumerate(expected, 1)
            ]
            assert final["attempts"] == expected
            checks = []
            if session["arm"] == "candidate" and preassigned and preloaded != "absent":
                checks = [{"witness": role, "verified": preloaded == "available"} for role in witness_roles]
            assert final["preloaded_checks"] == checks
            counts[session["arm"]] += len(trace["contacts"])
    assert counts["schedule_broadcast"] == 26
    return counts, disclosures


def inspect(root):
    all_cells = defaultdict(list)
    two_loss = defaultdict(list)
    outcomes = Counter()
    for erased in (1, 2, 3):
        role_root = root / f"role-{erased}"
        inputs = json.loads((role_root / "inputs.json").read_text())
        cases = {case["root"]: case for case, _ in inputs["cases"]}
        assert len(cases) == 12 and sum(len(c["routes"]) for c in cases.values()) == 26
        truth = {key: source_from_all_receipts(case) for key, case in cases.items()}
        assert Counter((x["disposition"], x.get("day")) for x in truth.values()) == {
            ("select", 81): 4, ("hold_conflict", None): 4, ("select", 80): 4
        }
        closure_roots = [key for key, case in cases.items() if case["local_closure"]]
        assert [len(cases[key]["routes"]) for key in closure_roots] == [3, 3, 4, 4]
        witness_roles = [role for role in (1, 2, 3) if role != erased]
        captures = rows(role_root / "captures.jsonl")
        observed = {(cell["mask"], cell["preload"]): cell for cell in captures}
        assert len(captures) == len(observed) == 48
        profiles = rows(role_root / "profiles.jsonl")
        audited = {(row["mask"], row["preload"], row["extra"]): row for row in profiles}
        assert len(profiles) == len(audited) == 144
        for mask in range(16):
            shared = None
            for condition in CONDITIONS:
                cell = observed[mask, condition]
                counts, disclosures = inspect_cell(cell, cases, closure_roots, truth, witness_roles)
                if shared is None:
                    shared = disclosures
                assert shared == disclosures
                outcomes["paired_cells"] += 1
                outcomes["source_decisions"] += 24
                for extra in range(3):
                    row = audited[mask, condition, extra]
                    assert row["erased_witness"] == erased
                    report = row["audit"]["report"]
                    cost = counts["candidate"] + extra
                    expected_meter = Counter({"delivered": counts["candidate"]})
                    expected_meter.update(request["outcome"] for request in inputs["assigned"][:extra])
                    assert [r["outcome"] for r in inputs["assigned"]] == ["timeout", "delivered"]
                    assert report["arms"]["candidate"]["physical_by_outcome"] == expected_meter
                    assert report["arms"]["candidate"]["standalone_pre_episode_contacts"] == extra
                    assert report["arms"]["candidate"]["standalone_contacts"] == row["candidate"] == cost
                    assert report["arms"]["schedule_broadcast"]["standalone_contacts"] == row["broadcast"] == 26
                    assert report["physical_contacts"] == cost + 26
                    assert all(arm["unauthorized_payer_contacts"] == 0 for arm in report["arms"].values())
                    assert report["candidate_contact_margin_met"] == row["margin"] == (10 * cost <= 7 * 26)
                    all_cells[condition, extra].append(cost)
                    if mask.bit_count() == 2:
                        two_loss[condition, extra].append(cost)
                    outcomes["cost_profiles"] += 1
                    outcomes["cost_passes" if cost <= 18 else "cost_failures"] += 1
    summary = []
    for condition in CONDITIONS:
        for extra in range(3):
            totals = all_cells[condition, extra]
            subset = two_loss[condition, extra]
            summary.append({"preload": condition, "extra": extra, "all_contacts": dict(sorted(Counter(totals).items())),
                            "all_passes": sum(n <= 18 for n in totals), "two_loss_contacts": dict(sorted(Counter(subset).items())),
                            "two_loss_passes": sum(n <= 18 for n in subset)})
    return {"scope": "review of fixed public development fixture", "outcomes": outcomes, "profiles": summary}


if __name__ == "__main__":
    print(json.dumps(inspect(Path(sys.argv[1])), indent=2, sort_keys=True))

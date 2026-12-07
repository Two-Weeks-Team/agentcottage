"""Validate the development scorer inputs against the separately pinned local captures."""

from collections import Counter
from copy import deepcopy
import hashlib
from itertools import product
import json
from pathlib import Path
import subprocess
import sys
import tarfile


STATES = {"complete": 16, "intermittent": 23, "unavailable": 30}
ARMS = {"candidate", "schedule_broadcast", "frozen_r21"}
PINS = {
    "archive": "b8e9c71976330654187290cf75ce21f9dbdfcc0eefa014ce1bb6ffdd12f22a64",
    "release": "9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83",
    "bridge": "c5a959ecf2d45f0e7468644a724823a67c9937cf70f306263dadc6e92f4e2dbe",
}


def pin(data):
    return hashlib.sha256(data).hexdigest()


def index(cells):
    return {(row["key"]["registry"], row["key"]["erased_witness"], row["key"]["mask"]): row for row in cells}


def load_captures(archive, plan, labels):
    assert pin(archive.read_bytes()) == PINS["archive"]
    roots = {row["id"]: row["schedule_endpoints"]
             for group in ("ordinary", "closure", "stale_or_conflict") for row in plan[group]}
    observed = {}
    with tarfile.open(archive, "r:gz") as bundle:
        for role in (1, 2, 3):
            cohort = json.load(bundle.extractfile(f"role-{role}/inputs.json"))["cohort"]
            assert len(cohort) == len(roots) == 12
            for case, expected in cohort:
                root = case["root"]
                assert expected == labels[root]["source"] and case["target"] == labels[root]["target"]
                assert [route["id"] for route in case["routes"]] == roots[root]
                assert all(route["granted"] and route["reachable"] and route["scope"] == "schedule"
                           for route in case["routes"])
            for line in bundle.extractfile(f"role-{role}/captures.jsonl"):
                profile = json.loads(line)
                mask = profile["mask"]
                if mask is None:
                    continue
                assert (role, mask) not in observed
                observed[role, mask] = {}
                for entry in profile["sessions"]:
                    arm, root, trace = (entry[key] for key in ("arm", "root", "trace"))
                    terminal = trace["finished"]
                    assert trace["exit"] == 0 and terminal["case_id"] == root and not terminal["unavailable"]
                    assert [item["route"] for item in trace["contacts"]] == terminal["attempts"]
                    assert [item["sequence"] for item in trace["contacts"]] == list(range(1, len(trace["contacts"]) + 1))
                    observed[role, mask][arm, root] = terminal
                assert len(observed[role, mask]) == 24
                for bit, entry in enumerate(plan["closure"]):
                    root = entry["id"]
                    candidate = observed[role, mask]["candidate", root]
                    second = (mask >> bit) & 1
                    route = roots[root][second]
                    assert candidate["attempts"] == roots[root][:second + 1]
                    assert candidate["relied_on_proof"] and len(candidate["checks"]) == 2
                    assert {check["witness"] for check in candidate["checks"]} == {1, 2, 3} - {role}
                    assert all(check["verified"] and check["route"] == route for check in candidate["checks"])
    assert observed.keys() == set(product(range(1, 4), range(16)))
    return observed, roots


def frozen_contacts(frozen, plan, roots):
    assert frozen["release_sha256"] == PINS["release"] and frozen["bridge_sha256"] == PINS["bridge"]
    assert frozen["paired_capture_sha256"] == PINS["archive"]
    projections = frozen["registry_conditions"]
    assert projections.keys() == STATES.keys()
    closure = {row["id"] for row in plan["closure"]}
    offered = {"complete": closure, "intermittent": set(plan["intermittent_roots"]), "unavailable": set()}
    for state, records in projections.items():
        assert records.keys() == roots.keys()
        assert sum(len(run["requests"]) for run in records.values()) == STATES[state]
        for root, run in records.items():
            assert run["error"] is None and all(phase["exit"] == 0 for phase in run["phases"])
            assert run["inquiry"]["registry_lookups"] == (root in closure)
            expected = [("registry", "registry", "delivered" if root in offered[state] else "timeout")] if root in closure else []
            if root not in offered[state]:
                expected += [("schedule", endpoint, "delivered") for endpoint in roots[root]]
            assert [(row["kind"], row["endpoint"], row["outcome"]) for row in run["requests"]] == expected
    return projections


def validate(runs, traces, projections, labels):
    cells = index(runs["cells"])
    assert len(cells) == len(runs["cells"]) == 144 and cells.keys() == set(product(STATES, range(1, 4), range(16)))
    for (state, role, mask), cell in cells.items():
        assert set(cell["policy"]["arms"]) == ARMS
        outcomes = {(row["arm"], row["root"]): row for row in cell["outcomes"]}
        policy = {(row["arm"], row["root"]): row["attempts"] for row in cell["policy"]["rows"]}
        actual = {}
        for row in cell["meter"]["requests"]:
            actual.setdefault((row["payer"], row["root"]), []).append(row)
        pairs = set(product(ARMS, labels))
        assert set(outcomes) == set(policy) == pairs
        for arm, root in sorted(pairs):
            meter = actual.get((arm, root), [])
            if arm == "frozen_r21":
                expected = projections[state][root]
                source = expected["inquiry"]
                requests = [(row["kind"], row["endpoint"], row["outcome"]) for row in expected["requests"]]
            else:
                source = traces[role, mask][arm, root]
                requests = [("schedule", route, "delivered") for route in source["attempts"]]
            claimed = [(row["kind"], row["endpoint"], row["outcome"]) for row in meter]
            if claimed != requests:
                raise ValueError(f"{state} role {role} mask {mask}: {arm}/{root} contact differs from pinned observation")
            assert [(row["kind"], row["endpoint"]) for row in policy[arm, root]] == [row[:2] for row in requests]
            assert outcomes[arm, root]["grant"] == source["grant"] == labels[root]["grant"]
            assert outcomes[arm, root]["source"] == source["source"] == labels[root]["source"]
            assert not outcomes[arm, root]["started"] and outcomes[arm, root]["written"] is None
    return {"cells": len(cells), "primary": sum(mask.bit_count() <= 2 for _, _, mask in cells),
            "arm_root_observations": sum(len(cell["outcomes"]) for cell in cells.values())}


def sources(replay, archive):
    plan, oracle, frozen = [json.loads((replay / f"{name}.json").read_bytes()) for name in ("plan", "oracle", "frozen")]
    labels = {row["root"]: row for row in oracle["rows"]}
    traces, roots = load_captures(archive, plan, labels)
    return traces, frozen_contacts(frozen, plan, roots), labels


def main():
    replay, archive, binary, out = (Path(value).resolve() for value in sys.argv[1:])
    out.mkdir()
    traces, projections, labels = sources(replay, archive)
    runs = json.loads((replay / "runs.json").read_bytes())
    coverage = validate(runs, traces, projections, labels)
    original = json.loads((replay / "score.json").read_bytes())["report"]
    assert original["primary_inconclusive"] == 99 and original["primary_passed"] == original["primary_failed"] == 0
    assert len(original["cells"]) == 144 and all(row["disposition"] == "inconclusive" for row in original["cells"])
    assert all(row["reason"] == "independently operated comparator missing" and len(row["compared"]) == 2
               for row in original["cells"])
    assert Counter(row["key"]["registry"] for row in original["cells"]) == dict.fromkeys(STATES, 48)

    changed = deepcopy(runs)
    cells = index(changed["cells"])
    complete, target = cells["complete", 1, 0], cells["unavailable", 1, 0]
    donor_ids = {item["id"] for item in complete["meter"]["requests"] if item["payer"] == "frozen_r21"}
    replaced_ids = {item["id"] for item in target["meter"]["requests"] if item["payer"] == "frozen_r21"}

    def replace(donor, recipient, take, discard=None):
        return [row for row in recipient if not (discard or take)(row)] + [row for row in donor if take(row)]

    for block, field, arm in (("meter", "requests", "payer"), ("policy", "rows", "arm")):
        target[block][field] = replace(complete[block][field], target[block][field], lambda row: row[arm] == "frozen_r21")
    target["allocation"]["rows"] = replace(complete["allocation"]["rows"], target["allocation"]["rows"],
                                           lambda row: row["request_id"] in donor_ids,
                                           lambda row: row["request_id"] in replaced_ids)
    target["outcomes"] = replace(complete["outcomes"], target["outcomes"], lambda row: row["arm"] == "frozen_r21")
    altered = out / "registry-condition-substitution.json"
    altered.write_text(json.dumps(changed, sort_keys=True, separators=(",", ":")) + "\n")
    cmd = [binary, "score-h1-crossed-development"]
    for path in (replay / "plan.json", replay / "oracle.json", altered):
        cmd.extend([path, pin(path.read_bytes())])
    scored = subprocess.run(cmd, capture_output=True, timeout=30)
    assert scored.returncode == 1 and not scored.stderr
    score = index(json.loads(scored.stdout)["report"]["cells"])["unavailable", 1, 0]
    assert score["planned_registry_roots"] == [] and score["arms"]["frozen_r21"]["charged"] == 16
    refused = subprocess.run([sys.executable, "-B", __file__, "--validate", replay, archive, altered],
                             capture_output=True, timeout=15)
    assert refused.returncode == 2 and not refused.stdout
    print(json.dumps({"scope": "development_only_condition_provenance", "baseline": coverage,
                      "frozen_charged": STATES, "positive_review_exit": 0,
                      "substitution": {"altered_sha256": pin(altered.read_bytes()),
                                       "original_scorer_exit": scored.returncode, "scored_frozen_total": 16,
                                       "retained_disposition": score["disposition"],
                                       "retained_reason": score["reason"], "reviewer_exit": refused.returncode,
                                       "reviewer_refusal": refused.stderr.decode().strip()}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    if sys.argv[1] == "--validate":
        replay, archive, run = map(Path, sys.argv[2:])
        try:
            summary = validate(json.loads(run.read_bytes()), *sources(replay, archive))
        except ValueError as error:
            print(error, file=sys.stderr)
            raise SystemExit(2)
        print(json.dumps(summary, sort_keys=True))
    else:
        main()

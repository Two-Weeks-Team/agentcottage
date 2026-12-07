from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile


CANONICAL_SHA = "84836d363c6bbecc9a8e36425e734f7bd556a812471aa27e77ca8a15f305b377"
JOINT_SHA = "773dda8ace89dddf065937e7e026244c0e949707b4feabb7ad797d1fe856ae0a"
CANONICAL_CONDITION = "relay-0000-erased-1-complete"
ABLATIONS = {"unversioned_source", "executor_claim"}
BUDGET_STRATA = {"ordinary", "complete_closure", "stale_conflict"}


def digest(data):
    return sha256(data).hexdigest()


def load(path, expected_sha, names):
    assert digest(path.read_bytes()) == expected_sha
    with tarfile.open(path, "r:gz") as archive:
        return {name: archive.extractfile(name).read() for name in names}


def index(rows, key):
    result = {key(row): row for row in rows}
    assert len(result) == len(rows), "duplicate scope"
    return result


def scope_key(scope):
    return scope["case"], scope["run"], scope["target"]


def condition_name(key):
    return f"relay-{key['mask']:04b}-erased-{key['erased_witness']}-{key['registry']}"


def terminal_differences(processes, captures):
    return sorted(run for run in processes if processes[run]["terminal_json"] != captures[run]["inquiry_terminal_json"])


canonical_path, joint_path = map(Path, sys.argv[1:])
canonical = load(canonical_path, CANONICAL_SHA, ("canonical/complete/plan.json", "canonical/complete/stdout.json"))
joint = load(joint_path, JOINT_SHA, ("joint-plan.json", "joint.json", "source.json", "stdout.json"))
canonical_plan = json.loads(canonical["canonical/complete/plan.json"])
canonical_grade = json.loads(canonical["canonical/complete/stdout.json"])
assert canonical_grade["plan_sha256"] == digest(canonical["canonical/complete/plan.json"])
canonical_slots = index(canonical_plan["assignments"], lambda row: (row["root"], row["arm"], row["condition"]))
canonical_scopes = index(canonical_plan["assignments"], lambda row: scope_key(row["scope"]))
canonical_runs = {row["scope"]["run"] for row in canonical_scopes.values()}
assert len(canonical_slots) == len(canonical_runs) == canonical_grade["report"]["assigned"] == 192
root_strata = index(canonical_plan["roots"], lambda row: row["id"])
assert len(root_strata) == 32 and set(Counter(row["stratum"] for row in root_strata.values()).values()) == {4}
assert len({row["arm"] for row in canonical_slots.values()}) == 6
for root, arm, condition in canonical_slots:
    assert condition == (CANONICAL_CONDITION if root_strata[root]["stratum"] in BUDGET_STRATA else "diagnostic")
counts = Counter(("budget" if condition == CANONICAL_CONDITION else "diagnostic", "ablation" if arm in ABLATIONS else "primary")
                 for _, arm, condition in canonical_slots)
assert counts == {("budget", "primary"): 48, ("budget", "ablation"): 24,
                  ("diagnostic", "primary"): 80, ("diagnostic", "ablation"): 40}

joint_grade = json.loads(joint["stdout.json"])
for header, path in (("joint_plan_sha256", "joint-plan.json"), ("joint_observations_sha256", "joint.json"),
                     ("source_observations_sha256", "source.json")):
    assert joint_grade[header] == digest(joint[path]), header
records = json.loads(joint["joint.json"])
plan = json.loads(joint["joint-plan.json"])["conditioned"]["joint"]
processes = index(json.loads(joint["source.json"])["processes"], lambda row: row["run"])
captures = index(records["capture"]["rows"], lambda row: row["scope"]["run"])
assigned = index(plan["rows"], lambda row: row["scope"]["run"])
effect = joint_grade["joint"]["effect_audit"]
graded = index(effect["rows"], lambda row: row["scope"]["run"])
assert len(assigned) == effect["assigned"] == 48 and set(assigned) == set(processes) == set(captures) == set(graded)
for run, planned in assigned.items():
    assert planned["scope"] == captures[run]["scope"] == graded[run]["scope"], run
    assert planned["key"] == joint_grade["condition"]["profiles"][0]["key"], run
assert not terminal_differences(processes, captures)
run = next(iter(processes))
literal = processes[run]["terminal_json"]
assert json.loads(literal + " ") == json.loads(literal)
changed = dict(processes)
changed[run] = {**processes[run], "terminal_json": literal + " "}
assert terminal_differences(changed, captures) == [run]

aliases = {f"public-{family}-{index}": f"{renamed}-{index}" for family, renamed in
           (("ordinary", "ordinary"), ("closure", "complete_closure"), ("held", "stale_conflict")) for index in range(4)}
scoped_aliases = {(aliases[row["scope"]["case"]], row["arm"], condition_name(row["key"])) for row in assigned.values()}
unscoped_aliases = {(root, arm) for root, arm, _ in scoped_aliases}
assert len(unscoped_aliases & {(root, arm) for root, arm, _ in canonical_slots}) == 48
assert not scoped_aliases & canonical_slots.keys()
assert not (assigned.keys() & canonical_runs)
assert not {scope_key(row["scope"]) for row in assigned.values()} & canonical_scopes.keys()
assert {condition for _, _, condition in scoped_aliases} == {"relay-0001-erased-1-complete"}
assert effect["audit_complete"] and effect["audit_unresolved"] == 0
assert joint_grade["report"]["primary_inconclusive"] == 99
assert joint_grade["cold_start"]["attested_comparator_startups"] == 12

summary = {
    "scope": "read-only inventory comparison of two disclosed development archives",
    "source_sha256": {"canonical": CANONICAL_SHA, "joint": JOINT_SHA},
    "canonical": {"roots": len(root_strata), "slots": len(canonical_slots), "budget_condition": CANONICAL_CONDITION,
                  "budget": {"primary": 48, "ablation": 24}, "diagnostic": {"primary": 80, "ablation": 40}},
    "joint": {"condition": "relay-0001-erased-1-complete", "assignments": len(assigned), "exact_terminal_links": len(processes),
              "effect_outcomes": dict(Counter(row["status"] for row in graded.values())), "h1_primary_inconclusive": 99,
              "modeled_comparator_declarations": 12},
    "join": {"loose_alias_arm_matches": 48, "after_condition_binding": 0, "literal_run_matches": 0, "literal_scope_matches": 0,
             "parsed_equal_changed_terminal": {"synthetic_run": run, "literal_mismatches": 1}, "actual_primary_slots_admitted": 0},
}
print(json.dumps(summary, indent=2, sort_keys=True))

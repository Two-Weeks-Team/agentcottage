from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile


def digest(raw):
    return sha256(raw).hexdigest()


def unique_index(rows, field):
    indexed = {row[field]: row for row in rows}
    assert len(indexed) == len(rows)
    return indexed


archive, replay, implementation = map(Path, sys.argv[1:])
pins = {
    "archive": "773dda8ace89dddf065937e7e026244c0e949707b4feabb7ad797d1fe856ae0a",
    "author_fixture_generator": "08408f89a823a942cf80be8d7baeef68fd0d93ad09ea841f4a395278b10de8b1",
    "source_admission": "eaa5f9cc563972a2e19b9ef0a705921164a18d86d12b3ed21992c044e01ff705",
}
for file, pin in zip((archive, replay, implementation), pins.values(), strict=True):
    assert digest(file.read_bytes()) == pin
names = ("source.json", "joint-plan.json", "comparator-startup.json", "stdout.json")
with tarfile.open(archive, "r:gz") as bundle:
    raw = {name: bundle.extractfile(name).read() for name in names}
source, plan, comparator, score = (json.loads(raw[name]) for name in names)
assert score["source_observations_sha256"] == digest(raw["source.json"])
assert score["joint_plan_sha256"] == digest(raw["joint-plan.json"])
assert plan["comparator_capture_sha256"] == digest(raw["comparator-startup.json"])
freeze = plan["freeze"]
for kind in ("artifact", "adapter"):
    label = f"synthetic comparator {kind} commitment"
    assert f'digest(b"{label}")' in replay.read_text()
    field = "policy_sha256" if kind == "artifact" else "adapter_sha256"
    assert freeze[field] == digest(label.encode())

assignments = {row["scope"]["run"]: row for row in plan["conditioned"]["joint"]["rows"]}
processes = unique_index(source["processes"], "run")
boundaries = unique_index(score["cold_start"]["runs"], "run")
declarations = unique_index([row["startup"] for row in comparator["rows"]], "run")
assert len(assignments) == 48 and set(assignments) == set(processes) == set(boundaries)
assert set(declarations) == {run for run, row in assignments.items() if row["arm"] == "independent_comparator"}

by_arm = defaultdict(Counter)
directory_origins = defaultdict(dict)
for run, assignment in assignments.items():
    process = processes[run]
    boundary = boundaries[run]["boundary"]
    arm = assignment["arm"]
    pin = assignment["directory_sha256"]
    root = assignment["scope"]["case"]
    counts = by_arm[arm]
    counts["assigned"] += 1
    counts[boundary] += 1
    counts["normalized_broker_values"] += sum(read["consumed_json"] is not None for read in process["reads"])
    counts["modern_child_inputs"] += sum(read["child_input_json"] is not None for read in process["reads"])
    assert process["startup_sha256"] == pin

    if boundary == "observed_pinned":
        assert process["interface"] == "modern_stream" and process["startup_json"] is not None
        directory = json.loads(process["startup_json"])["directory_json"]
    elif boundary == "observed_frozen":
        assert process["interface"] == "frozen_r21" and process["startup_json"] is None
        directory = process["frozen"]["directory_json"]
        counts["frozen_child_inputs"] += len(process["frozen"]["invocations"])
        assert all(invocation["input_json"] for invocation in process["frozen"]["invocations"])
    elif boundary == "attested_comparator":
        assert process["interface"] == "common_adapter" and process["startup_json"] is None and "frozen" not in process
        assert all(read["child_input_json"] is None for read in process["reads"])
        declared = declarations[run]
        assert declared["policy_sha256"] == freeze["policy_sha256"] and declared["adapter_sha256"] == freeze["adapter_sha256"]
        assert declared["profile"] == assignment["key"] and declared["case_id"] == root
        assert declared["source_terminal_sha256"] == digest(process["terminal_json"].encode())
        directory = declared["directory_json"]
    else:
        assert boundary == "opaque_startup" and process["startup_json"] is None
        continue
    assert digest(directory.encode()) == pin
    directory_origins[root][arm] = directory

for directories in directory_origins.values():
    assert len(set(directories.values())) == 1
assert len(directory_origins) == 12
assert all(counts["assigned"] == 12 for counts in by_arm.values())
independent = by_arm["independent_comparator"]
assert independent["attested_comparator"] == 12 and independent["normalized_broker_values"] == 26
assert not independent["modern_child_inputs"] and not independent["frozen_child_inputs"]
assert score["cold_start"]["observed_proof_free_startups"] == 33
assert score["coverage"]["confirmed_attempts"] == 98 and score["joint"]["assigned"] == 48
assert score["report"]["primary_inconclusive"] == 99

summary = {"scope": "disclosed synthetic interface evidence inventory", "input_sha256": pins,
           "arms": {arm: dict(counts) for arm, counts in by_arm.items()},
           "roots_with_equal_supplied_directory_bytes": len(directory_origins),
           "comparator_actual_executable_or_adapter_bytes_observed": 0,
           "comparator_policy_commitment": freeze["policy_sha256"], "comparator_adapter_commitment": freeze["adapter_sha256"],
           "confirmed_attempts": 98, "effect_assignments": 48, "primary_profiles_inconclusive": 99}
print(json.dumps(summary, indent=2, sort_keys=True))

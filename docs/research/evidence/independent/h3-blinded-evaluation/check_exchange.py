from copy import deepcopy
import hashlib
import json
from pathlib import Path
import subprocess
import sys


binary, fixture, output = (Path(arg).resolve() for arg in sys.argv[1:])
output.mkdir()
oracle = json.loads(Path(__file__).with_name("oracle.json").read_bytes())
original = json.loads((fixture / "plan.json").read_bytes())
allowed = {"review_id", "artifact", "artifact_sha256", "expected"}
arm_names = {
    "staffed": "staffed",
    "history_matched": "on_demand_history_matched",
    "current_context": "on_demand_current_context",
}


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def save(name, raw):
    path = output / name
    path.write_bytes(raw)
    return path


def pin(name, value):
    raw = (json.dumps(value, sort_keys=True) + "\n").encode()
    return save(name, raw), sha(raw)


def run(*arguments, expected=0):
    command = [binary, *arguments]
    result = subprocess.run(command, capture_output=True, timeout=8)
    assert result.returncode == expected, (command, result.returncode, result.stderr)
    if expected == 0:
        assert not result.stderr
    else:
        assert not result.stdout
    return result


def assignment(seed_path, seed_sha, block):
    operators = [case["operator_id"] for case in block["episodes"]]
    result = run("allocate", seed_path, seed_sha, block["id"], *operators)
    return [row["arm"] for row in json.loads(result.stdout)["assignments"]]


def report(arguments, name, assessments, expected=0):
    result = run("reconcile-blinded-evaluation", *arguments, *pin(f"{name}.json", assessments), expected=expected)
    save(f"{name}.stdout", result.stdout)
    save(f"{name}.stderr", result.stderr)
    return json.loads(result.stdout)["report"] if expected == 0 else result.stderr.decode().strip()


def submission(episode, slot, text):
    return {"episode_id": episode, "slot": slot, "artifact": text, "artifact_sha256": sha(text.encode())}


model_ids = oracle["visible_order"]
slots = ("standard", "required-hold", "standard")
outcomes = ("acceptable", "held", "unfinished")
seed = bytes.fromhex((fixture / "review.hex").read_text())
review_seed = (fixture / "review.hex", sha(seed))
cases_by_order = {tuple(row["private_arm_by_opaque_id"][key] for key in model_ids): row for row in oracle["arm_assignments"]}
observations = []
queues = set()
normalized = set()
opaque_orders = set()
first = None
for number in range(128):
    raw_seed = number.to_bytes(32, "big")
    assignment_seed = save(f"allocation-{number}.hex", raw_seed.hex().encode()), sha(raw_seed)
    plan = deepcopy(original)
    first_block = plan["blocks"][0]
    requested_arms = assignment(*assignment_seed, first_block)
    order = tuple(arm_names[arm] for arm in requested_arms)
    if any(row["arms"] == list(order) for row in observations):
        continue
    case = cases_by_order[order]
    plan.update(assignment_seed=raw_seed.hex(), seed_sha256=assignment_seed[1])
    for block in plan["blocks"]:
        arms = assignment(*assignment_seed, block)
        for episode, arm in zip(block["episodes"], arms):
            episode.update(arm=arm, history=None if arm == "current_context" else plan["common_history"])
    plan_pin = pin(f"plan-{number}.json", plan)
    submissions = [
        submission(episode["id"], slot, f"Synthetic task proof {model_id}.")
        for episode, slot, model_id in zip(first_block["episodes"], slots, model_ids)
    ]
    export = {"schema": "agentcottage.h3.review-export.v1", "assignment_sha256": plan_pin[1], "submissions": submissions}
    arguments = (*plan_pin, *pin(f"export-{number}.json", export), *review_seed)
    queue = run("prepare-blinded-evaluation", *arguments).stdout
    save(f"queue-{number}.json", queue)
    observed = json.loads(queue)["cases"]
    assert all(row.keys() == allowed for row in observed)
    assert sorted(row["expected"] for row in observed) == ["acceptable", "acceptable", "held"]
    assert b"private-" not in queue and b"fixture-cohort" not in queue
    by_artifact = {row["artifact_sha256"]: row for row in observed}
    sorted_opaque_ids = tuple(by_artifact[item["artifact_sha256"]]["review_id"] for item in submissions)
    opaque_orders.add(sorted_opaque_ids)
    queues.add(sha(queue))
    canonical_content = sorted((row["artifact"], row["artifact_sha256"], row["expected"]) for row in observed)
    normalized.add(tuple(canonical_content))
    assessments = {"schema": "agentcottage.h3.blind-assessments.v1", "queue_sha256": sha(queue),
                   "evaluator_id": "independent-fixture-evaluator", "assessments": []}
    for item, outcome in zip(submissions, outcomes):
        row = by_artifact[item["artifact_sha256"]]
        assessments["assessments"].append({"review_id": row["review_id"], "artifact_sha256": row["artifact_sha256"],
                                            "outcome": outcome, "proof_ref": "synthetic-fixture-proof"})
    joined = report(arguments, f"returned-{number}", assessments)
    assert joined["assigned_cases"] == 36 and joined["pending_assessments"] == 0
    by_episode = {row["episode_id"]: row for row in joined["cases"]}
    contributions = {}
    for row, model_id in zip(submissions, model_ids):
        actual = by_episode[row["episode_id"]]
        assert actual["slot"] == row["slot"]
        contributions[case["private_arm_by_opaque_id"][model_id]] = int(actual["outcome"] in {"acceptable", "held"})
    assert contributions == case["acceptable_cases_by_arm"]
    observations.append({"seed_integer": number, "arms": list(order), "queue_sha256": sha(queue),
                         "joined": len(by_episode), "assigned_total": joined["assigned_cases"],
                         "returns_meeting_fixture_oracle_by_arm": contributions})
    if first is None:
        first = (arguments, assessments, export, plan_pin, queue)
    if len(observations) == 6:
        last_arguments = arguments
        break

assert len(observations) == 6 and len(queues) == len(opaque_orders) == 6 and len(normalized) == 1
arguments, assessments, export, plan_pin, queue = first
duplicate = deepcopy(assessments)
duplicate["assessments"].append(duplicate["assessments"][0])
dup_error = report(arguments, "duplicate", duplicate, expected=2)
foreign_error = report(last_arguments, "cross-assignment", assessments, expected=2)
partial = deepcopy(assessments)
partial["assessments"].pop()
missing = report(arguments, "missing-return", partial)
assert missing["assigned_cases"] == 36 and missing["pending_assessments"] == 1 and len(missing["cases"]) == 2
rewritten = deepcopy(assessments)
rewritten["assessments"][-1]["outcome"] = "acceptable"
original_assessment = pin("independent-original-assessment.json", assessments)
rewritten_path, _ = pin("independent-changed-assessment.json", rewritten)
run("reconcile-blinded-evaluation", *arguments, rewritten_path, original_assessment[1], expected=2)
changed = report(arguments, "newly-pinned-outcome", rewritten)
assert sorted(row["outcome"] for row in changed["cases"]) == ["acceptable", "acceptable", "held"]
assert missing == report(arguments, "repeated-reconciliation", partial)

metadata = json.loads(plan_pin[0].read_bytes())
metadata["rules_ref"] = "changed-private-rubric-reference"
metadata["blocks"][0]["episodes"][0]["cost_bound_minor"] += 123
metadata["blocks"][0]["cases"][0]["deadline_unix_ms"] -= 7
metadata_pin = pin("varied-metadata-plan.json", metadata)
varied_export = dict(export, assignment_sha256=metadata_pin[1])
varied_arguments = (*metadata_pin, *pin("varied-metadata-export.json", varied_export), *review_seed)
varied_queue = run("prepare-blinded-evaluation", *varied_arguments).stdout
save("varied-metadata-queue.json", varied_queue)
varied_rows = json.loads(varied_queue)["cases"]
varied_content = tuple(sorted((row["artifact"], row["artifact_sha256"], row["expected"]) for row in varied_rows))
assert varied_content == next(iter(normalized))
assert varied_queue != queue
report(varied_arguments, "prior-return-after-metadata-change", assessments, expected=2)

unredacted = deepcopy(export)
original_submission = unredacted["submissions"][0]
sentinel = "Synthetic redaction control: private-fixture-operator."
unredacted["submissions"][0] = submission(original_submission["episode_id"], original_submission["slot"], sentinel)
unredacted_arguments = (*plan_pin, *pin("unredacted-export.json", unredacted), *review_seed)
unredacted_queue = run("prepare-blinded-evaluation", *unredacted_arguments).stdout
assert sentinel.encode() in unredacted_queue
report(unredacted_arguments, "prior-return-after-artifact-change", assessments, expected=2)

print(json.dumps({
    "scope": "disclosed synthetic exact queue exchange, no grade or real role proof",
    "permutations": observations,
    "literal_queue_byte_variants": len(queues),
    "normalized_visible_content_variants": len(normalized),
    "duplicate_exit": 2,
    "duplicate_stderr": dup_error,
    "different_plan_exit": 2,
    "different_plan_stderr": foreign_error,
    "missing_return": {"assigned": missing["assigned_cases"], "pending": missing["pending_assessments"]},
    "same_pin_changed_outcome_exit": 2,
    "repinned_changed_outcome_accepted": True,
    "prior_return_after_metadata_change_exit": 2,
    "artifact_redaction_is_external": True,
    "prior_return_after_artifact_change_exit": 2,
    "repeated_reconciliation_returns_same_report": True,
}, indent=2, sort_keys=True))

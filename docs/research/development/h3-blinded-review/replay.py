"""Exercise the private H3 CLI with disclosed synthetic work and reviewer IDs."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys

binary = Path(sys.argv[1]).resolve()
out = Path(sys.argv[2]).resolve()
out.mkdir()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def save(name, data):
    path = out / name
    path.write_bytes(data)
    return path


def pinned(name, data):
    raw = json.dumps(data, sort_keys=True).encode() + b"\n"
    return [save(name, raw), digest(raw)]


def run(*args):
    return subprocess.run([str(binary), *map(str, args)], capture_output=True, timeout=10, check=False)


def success(*args):
    result = run(*args)
    assert result.returncode == 0 and not result.stderr, result.stderr.decode()
    return result.stdout


assignment_seed, review_seed = bytes([42]) * 32, bytes([57]) * 32
assignment = [save("assignment.hex", assignment_seed.hex().encode()), digest(assignment_seed)]
secret = [save("review.hex", review_seed.hex().encode()), digest(review_seed)]
history = {"snapshot_sha256": digest(b"common fixture"), "scope_ref": "fixture-scope",
           "cutoff_unix": 900, "delivery_ref": "fixture-custody"}
blocks = []
for block in range(6):
    block_id = f"fixture-block-{block}"
    operators = [f"private-operator-{block}-{index}" for index in range(3)]
    arms = json.loads(success("allocate", *assignment, block_id, *operators))["assignments"]
    episodes = []
    for index, row in enumerate(arms):
        arm = row["arm"]
        episodes.append({"id": f"private-episode-{block}-{index}", **row,
                         "consent_ref": "fixture-consent", "authority_ref": "fixture-approval",
                         "qualification_ref": "fixture-qualified", "active_bound_ms": 600000,
                         "cost_bound_minor": 2000, "history": None if arm == "current_context" else history})
    blocks.append({"id": block_id, "match_ref": "fixture-match", "window_start_unix_ms": 1000000,
                   "window_end_unix_ms": 1700000, "cases": [
                       {"slot": "standard", "expected": "acceptable", "deadline_unix_ms": 1550000},
                       {"slot": "required-hold", "expected": "held", "deadline_unix_ms": 1600000},
                   ], "episodes": episodes})
plan = pinned("plan.json", {"schema": "agentcottage.h3.feasibility-plan.v1", "cohort_id": "fixture-cohort",
                           "assignment_seed": assignment_seed.hex(), "seed_sha256": digest(assignment_seed),
                           "coordinator_id": "fixture-steward", "roster_commitment_ref": "fixture-roster",
                           "assignment_commitment_ref": "fixture-commitment", "rules_ref": "fixture-rules",
                           "cost_basis_ref": "fixture-rates", "currency": "KRW",
                           "common_history": history, "blocks": blocks})
submissions = []
for index in range(2):
    artifact = f"Redacted fixture output {index}"
    submissions.append({"episode_id": blocks[0]["episodes"][index]["id"], "slot": "standard",
                        "artifact": artifact, "artifact_sha256": digest(artifact.encode())})
export = pinned("export.json", {"schema": "agentcottage.h3.review-export.v1",
                                "assignment_sha256": plan[1], "submissions": submissions})
queue = success("prepare-blinded-evaluation", *plan, *export, *secret)
save("evaluator-queue.json", queue)
rows = json.loads(queue)["cases"]
assert len(rows) == 2
assert all(row.keys() == {"artifact", "artifact_sha256", "expected", "review_id"} for row in rows)
assert b"private-" not in queue and b"fixture-cohort" not in queue
picked = rows[0]
assessment = {"schema": "agentcottage.h3.blind-assessments.v1", "queue_sha256": digest(queue),
              "evaluator_id": "fixture-independent-evaluator", "assessments": [{
                  "review_id": picked["review_id"], "artifact_sha256": picked["artifact_sha256"],
                  "outcome": "acceptable", "proof_ref": "fixture-blind-proof",
              }]}
result = success("reconcile-blinded-evaluation", *plan, *export, *secret, *pinned("assessment.json", assessment))
save("steward-result.json", result)
report = json.loads(result)["report"]
source = next(row for row in submissions if row["artifact_sha256"] == picked["artifact_sha256"])
assert report["cases"][0]["episode_id"] == source["episode_id"]
assert report["assigned_cases"] == 36 and report["pending_assessments"] == 1
assessment["queue_sha256"] = digest(b"unrelated queue")
refused = run("reconcile-blinded-evaluation", *plan, *export, *secret, *pinned("foreign.json", assessment))
assert refused.returncode == 2 and not refused.stdout and b"does not bind the queue" in refused.stderr
save("foreign.stderr", refused.stderr)
print(json.dumps({"assigned": 36, "queued": 2, "joined": 1, "pending": 1, "foreign_exit": 2}))

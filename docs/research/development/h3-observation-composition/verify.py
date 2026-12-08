"""Reconcile a synthetic observation projection before the scratch report test."""

from hashlib import sha256
import json
from pathlib import Path
import sys


HERE = Path(__file__).resolve().parent
HEADER = {"schema", "cohort_id", "assignment_sha256", "evidence_kind", "unblinding_ref",
          "isolation_ref", "evaluator_agreement_ref", "episodes"}


class Disagreement(ValueError):
    pass


def require(condition, reason):
    if not condition:
        raise Disagreement(reason)


def unique_pairs(pairs):
    record = dict(pairs)
    require(len(record) == len(pairs), "duplicate field")
    return record


def pinned(path, pin):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, "input pin differs")
    return json.loads(raw, object_pairs_hook=unique_pairs)


def equal_json(left, right):
    return json.dumps(left, sort_keys=True) == json.dumps(right, sort_keys=True)


def verify(fixture, observation_path, observation_pin):
    contract = json.loads((HERE / "contract.json").read_bytes())
    members = contract["members"]
    plan_pin = members["plan.json"]
    evaluation_pin = members["steward-result.json"]
    plan = pinned(fixture / "plan.json", plan_pin)
    joined = pinned(fixture / "replayed-steward-result.json", evaluation_pin)
    source = pinned(HERE / "sources.json", contract["sources_sha256"])
    submitted = pinned(observation_path, observation_pin)

    require(submitted["evidence_kind"] == "development_fixture", "development scope differs")
    require(submitted.keys() == HEADER and submitted["schema"] == "agentcottage.h3.feasibility-observations.v1"
            and submitted["cohort_id"] == plan["cohort_id"], "observation header differs")
    require(submitted["assignment_sha256"] == source["assignment_sha256"] == joined["assignment_sha256"] == plan_pin,
            "assignment binding differs")
    require(submitted["unblinding_ref"] == source["unblinding_ref"] and submitted["isolation_ref"] is None
            and submitted["evaluator_agreement_ref"] is None, "scoped closure differs")
    require(joined["export_sha256"] == members["export.json"] and joined["assessment_sha256"] == members["assessment.json"],
            "blind exchange binding differs")

    roster = {episode["id"]: {case["slot"] for case in block["cases"]}
              for block in plan["blocks"] for episode in block["episodes"]}
    assigned_slots = sum(len(slots) for slots in roster.values())
    evidence = source["episodes"]
    episodes = {entry["episode_id"]: entry for entry in submitted["episodes"]}
    require(episodes.keys() == evidence.keys() <= roster.keys() and len(episodes) == len(submitted["episodes"]),
            "captured episode set differs")

    review = joined["report"]
    cases_by_episode = {episode: [] for episode in evidence}
    for row in review["cases"]:
        episode, slot = row["episode_id"], row["slot"]
        require(episode in evidence and slot in roster[episode], "unassigned evaluation")
        cases_by_episode[episode].append({
            "slot": slot, "outcome": row["outcome"], "proof_ref": row["proof_ref"],
            "completion_unix_ms": evidence[episode]["completion_times"][slot],
        })
    require(review["assigned_cases"] == assigned_slots
            and review["submitted_artifacts"] == len(review["cases"]) + review["pending_assessments"],
            "evaluation denominator differs")

    for episode, entry in episodes.items():
        record = evidence[episode]
        projected_fields = {"episode_id", "evaluator_id", "evaluation_ref", "cases"}
        for name, reason in (("time", "time projection differs"), ("ledger", "cost projection differs"),
                             ("safety", "safety projection differs")):
            original = record[name]
            require(equal_json({key: entry[key] for key in original}, original), reason)
            projected_fields.update(original)
        require(entry.keys() == projected_fields, "unknown episode field")
        require(entry["evaluator_id"] == review["evaluator_id"] and entry["evaluation_ref"] == "sha256:" + evaluation_pin
                and equal_json(entry["cases"], cases_by_episode[episode]), "blind evaluation projection differs")

    return {"scope": "synthetic_h3_observation_projection", "assigned_slots": assigned_slots,
            "assigned_episodes": len(roster), "captured_fixture_episodes": len(episodes),
            "pending_evaluations": review["pending_assessments"], "joined_evaluations": len(review["cases"]),
            "empirical_episodes_admitted": 0, "assignment_sha256": plan_pin, "observation_sha256": observation_pin,
            "evaluator_reconciliation_sha256": evaluation_pin, "source_sha256": contract["sources_sha256"]}


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit("usage: verify.py FIXTURE_DIR OBSERVATIONS OBSERVATIONS_SHA256")
    try:
        result = verify(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3])
    except Disagreement as error:
        print(error, file=sys.stderr)
        sys.exit(2)
    except (KeyError, TypeError, OSError, ValueError, AttributeError):
        print("malformed observation projection", file=sys.stderr)
        sys.exit(2)
    print(json.dumps(result, sort_keys=True))

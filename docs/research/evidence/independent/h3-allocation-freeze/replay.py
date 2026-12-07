from copy import deepcopy
from hashlib import sha256
from itertools import permutations
import json
from pathlib import Path
import subprocess
import sys


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())
SEED = bytes.fromhex(ORACLE["seed_hex"])
ARMS = tuple(permutations(("staffed", "history_matched", "current_context")))
DOMAIN = b"agentcottage-h3-matched-allocation-v1\0"


def encode(value):
    return (json.dumps(value, indent=2, sort_keys=True) + "\n").encode()


def digest(raw):
    return sha256(raw).hexdigest()


def independent_draw(block_id, seed):
    prefix = DOMAIN + seed
    for counter in range(1024):
        draw = sha256(prefix + counter.to_bytes(4, "big") + block_id.encode()).digest()[0]
        if draw < 252:
            return counter, draw, list(ARMS[draw % 6])
    raise AssertionError("bounded oracle found no draw")


def roster_projection(plan):
    roster = deepcopy(plan)
    for field in ("assignment_seed", "seed_sha256", "assignment_commitment_ref"):
        del roster[field]
    for block in roster["blocks"]:
        for episode in block["episodes"]:
            del episode["arm"], episode["history"]
    return roster


def apply_seed(plan, seed):
    plan["assignment_seed"] = seed.hex()
    plan["seed_sha256"] = digest(seed)
    for block in plan["blocks"]:
        _, _, arms = independent_draw(block["id"], seed)
        ordered = sorted(block["episodes"], key=lambda episode: episode["operator_id"])
        for episode, arm in zip(ordered, arms, strict=True):
            episode["arm"] = arm
            episode["history"] = None if arm == "current_context" else plan["common_history"]


def prepare(fixtures):
    fixtures.mkdir()
    plan = {
        "schema": "agentcottage.h3.feasibility-plan.v1",
        "cohort_id": "development-only",
        "coordinator_id": "development-coordinator",
        "roster_commitment_ref": "fixture:roster-before-seed",
        "assignment_commitment_ref": "fixture:assignment-before-episodes",
        "rules_ref": "fixture:rules",
        "cost_basis_ref": "fixture:cost",
        "currency": "USD",
        "common_history": {"snapshot_sha256": digest(b"development history"), "scope_ref": "fixture:scope",
                           "cutoff_unix": 1, "delivery_ref": "fixture:delivery"},
        "blocks": [],
    }
    for index, expected in enumerate(ORACLE["blocks"]):
        block = {"id": expected["id"], "match_ref": f"fixture:match-{index}", "window_start_unix_ms": 1000,
                 "window_end_unix_ms": 2000, "cases": [{"slot": "slot-0", "expected": "acceptable",
                                                        "deadline_unix_ms": 1900}], "episodes": []}
        for letter in "abc":
            ref = f"{index}-{letter}"
            episode = {"id": f"development-episode-{ref}", "operator_id": f"development-op-{ref}",
                       "consent_ref": f"fixture:consent-{ref}", "authority_ref": f"fixture:authority-{ref}",
                       "qualification_ref": f"fixture:qualification-{ref}", "active_bound_ms": 900,
                       "cost_bound_minor": 200}
            block["episodes"].append(episode)
        plan["blocks"].append(block)
    apply_seed(plan, SEED)
    roster = encode(roster_projection(plan))
    (fixtures / "frozen-roster.json").write_bytes(roster)
    (fixtures / "frozen-pins.json").write_bytes(encode({"roster_sha256": digest(roster), "seed_sha256": digest(SEED)}))
    (fixtures / "seed.hex").write_text(SEED.hex() + "\n")

    short = deepcopy(plan)
    short["blocks"].pop()
    changed_block = deepcopy(plan)
    changed_block["blocks"][-1]["id"] = "development-block-renamed"
    apply_seed(changed_block, SEED)
    changed_seed = deepcopy(plan)
    apply_seed(changed_seed, SEED[::-1])
    wrong_arm = deepcopy(plan)
    wrong_arm["blocks"][0]["episodes"][0]["arm"] = "staffed"
    for name, data in (("complete", plan), ("short", short), ("changed_block", changed_block),
                       ("changed_seed", changed_seed), ("wrong_arm", wrong_arm)):
        (fixtures / f"{name}.json").write_bytes(encode(data))


def replay(binary, fixtures, output):
    output.mkdir()
    frozen = json.loads((fixtures / "frozen-pins.json").read_bytes())
    expected_seed = digest(SEED)
    assert frozen["seed_sha256"] == expected_seed
    assert digest((fixtures / "frozen-roster.json").read_bytes()) == frozen["roster_sha256"]

    def invoke(name, *arguments):
        result = subprocess.run([binary, *arguments], capture_output=True, timeout=4, check=False)
        trace = {"argv": ["PINNED-BINARY", *[f"$fixtures/{arg.name}" if isinstance(arg, Path) else arg
                                             for arg in arguments]], "exit": result.returncode,
                 "stdout": result.stdout.decode(), "stderr": result.stderr.decode()}
        (output / f"{name}.json").write_bytes(encode(trace))
        return trace

    confirmed_blocks = []
    for index, expected in enumerate(ORACLE["blocks"]):
        block = expected["id"]
        assert independent_draw(block, SEED) == (expected["counter"], expected["first_byte"], expected["sorted_arms"])
        ids = [f"development-op-{index}-{letter}" for letter in "abc"]
        oracle_mapping = dict(zip(ids, expected["sorted_arms"], strict=True))
        for order, operators in enumerate(permutations(ids)):
            got = invoke(f"{block}-order-{order}", "allocate", fixtures / "seed.hex", expected_seed, block, *operators)
            assert got["exit"] == 0 and not got["stderr"], got
            assignment = json.loads(got["stdout"])
            assert assignment["block_id"] == block
            assert [row["operator_id"] for row in assignment["assignments"]] == list(operators)
            assert {row["operator_id"]: row["arm"] for row in assignment["assignments"]} == oracle_mapping
        confirmed_blocks.append({**expected, "matching_orders": 6, "operator_to_arm": oracle_mapping})

    cases = {}
    original_pin = digest((fixtures / "complete.json").read_bytes())
    for name, expected in ORACLE["expected_controls"].items():
        path = fixtures / f"{name}.json"
        if name == "wrong_seed_pin":
            trace = invoke(name, "allocate", fixtures / "seed.hex", "0" * 64, ORACLE["blocks"][0]["id"],
                           "development-op-0-a", "development-op-0-b", "development-op-0-c")
        else:
            if name == "wrong_plan_pin":
                path = fixtures / "changed_block.json"
            pin = original_pin if name == "wrong_plan_pin" else digest(path.read_bytes())
            trace = invoke(name, "verify-plan", path, pin)
        observed = {"exit": trace["exit"]}
        if trace["exit"] == 0:
            grade = json.loads(trace["stdout"])
            plan = json.loads(path.read_bytes())
            assert grade["scope"] == "feasibility_assignment_structure" and grade["minimum_matched_blocks"] == 6
            assert grade["assigned_cases"] == grade["assigned_episodes"] and not trace["stderr"]
            observed.update(blocks=grade["matched_blocks"], episodes=grade["assigned_episodes"],
                            roster_matches=digest(encode(roster_projection(plan))) == frozen["roster_sha256"],
                            seed_matches=digest(bytes.fromhex(plan["assignment_seed"])) == frozen["seed_sha256"],
                            minimum_met=grade["matched_blocks"] >= grade["minimum_matched_blocks"])
        else:
            assert not trace["stdout"], trace
            observed["reason"] = expected["reason"]
            assert observed["reason"] in trace["stderr"], trace
        assert observed == expected, (name, observed, expected)
        cases[name] = observed
    summary = {"scope": "development-only assignment and commitment check", "binary_sha256": digest(binary.read_bytes()),
               "frozen_pins": frozen, "blocks": confirmed_blocks, "allocation_replays": 36,
               "controls": cases, "actual_enrollment_or_outcomes": 0}
    print(encode(summary).decode(), end="")


if sys.argv[1] == "prepare":
    prepare(Path(sys.argv[2]).resolve())
else:
    assert sys.argv[1] == "replay"
    replay(*(Path(value).resolve() for value in sys.argv[2:]))

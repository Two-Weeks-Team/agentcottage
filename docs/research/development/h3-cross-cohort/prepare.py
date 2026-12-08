"""Build the frozen cross-cohort controls from the disclosed allocation fixture."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile


def encode(value):
    return (json.dumps(value, indent=2, sort_keys=True) + "\n").encode()


def digest(data):
    return sha256(data).hexdigest()


def check_binary(binary):
    if digest(Path(binary).read_bytes()) != "c438bb831d89e9554c568cd6062006c186504084e881088d3fd90717182b28d9":
        raise ValueError("different locked H3 binary")


def confirmation(pilot, binary):
    plan = deepcopy(pilot)
    seed = bytes(reversed(range(32)))
    plan.update(cohort_id="development-confirmation-structure", roster_commitment_ref="fixture:separate-confirmation-roster",
                assignment_commitment_ref="fixture:separate-confirmation-plan", assignment_seed=seed.hex(), seed_sha256=digest(seed))
    plan["blocks"] = []
    with tempfile.TemporaryDirectory(prefix="agentcottage-h3-cohort-seed-") as folder:
        seed_file = Path(folder) / "seed.hex"
        seed_file.write_text(seed.hex() + "\n")
        for index in range(12):
            template = deepcopy(pilot["blocks"][index % len(pilot["blocks"])])
            template.update(id=f"confirmation-fixture-block-{index}", match_ref=f"fixture:confirmation-match-{index}")
            for letter, episode in zip("abc", template["episodes"], strict=True):
                alias = f"confirmation-fixture-operator-{index}-{letter}"
                episode.update(id=f"confirmation-fixture-episode-{index}-{letter}", operator_id=alias,
                               consent_ref=f"fixture:consent:{alias}", authority_ref=f"fixture:authority:{alias}",
                               qualification_ref=f"fixture:qualification:{alias}")
            aliases = [entry["operator_id"] for entry in template["episodes"]]
            result = json.loads(subprocess.check_output(
                [binary, "allocate", str(seed_file), digest(seed), template["id"], *aliases], timeout=5,
            ))
            arms = {row["operator_id"]: row["arm"] for row in result["assignments"]}
            for episode in template["episodes"]:
                episode["arm"] = arms[episode["operator_id"]]
                episode["history"] = None if episode["arm"] == "current_context" else plan["common_history"]
            plan["blocks"].append(template)
    return plan


def mapping(plan, raw, first_token):
    episodes = [episode for block in plan["blocks"] for episode in block["episodes"]]
    rows = [dict(episode=episode["id"], operator=episode["operator_id"], subject=f"fixture-token-{first_token+index:03}")
            for index, episode in enumerate(episodes)]
    return dict(namespace="development-h3-linkage-v1", plan_sha256=digest(raw), cohort=plan["cohort_id"], rows=rows)


def prepare(prior, binary, out):
    if digest(Path(prior).read_bytes()) != "f959c173fdfafbe3e0cb9b6ba10445947c3c25534c80c183801c535ec8f06329":
        raise ValueError("different disclosed allocation archive")
    check_binary(binary)
    with tarfile.open(prior) as archive:
        pilot_raw = archive.extractfile("fixtures/complete.json").read()
    pilot = json.loads(pilot_raw)
    confirm = confirmation(pilot, binary)
    confirm_raw = encode(confirm)
    base = {"pilot": mapping(pilot, pilot_raw, 0), "confirmation": mapping(confirm, confirm_raw, 100)}
    p0, c0, c1 = base["pilot"]["rows"][0], base["confirmation"]["rows"][0], base["confirmation"]["rows"][1]
    overlap = {"action": "set_subject", "episode": c0["episode"], "subject": p0["subject"]}
    cases = {
        "disjoint": [],
        "renamed_overlap": [overlap],
        "within_confirmation_repeat": [{"action": "set_subject", "episode": c0["episode"], "subject": c1["subject"]}],
        "overlap_and_missing": [overlap, {"action": "remove", "episode": c1["episode"]}],
        "unmatched_episode": [{"action": "append", "row": {"episode": "fixture-extra-episode", "operator": "fixture-extra-alias",
                                                           "subject": "fixture-token-999"}}],
        "foreign_plan": [{"action": "replace_field", "field": "plan_sha256", "value": "0" * 64}],
        "foreign_namespace": [{"action": "replace_field", "field": "namespace", "value": "different-fixture-namespace"}],
        "overlap_and_conflicting_row": [overlap, {"action": "append", "row": {**c1, "subject": "fixture-token-999"}}],
    }
    out.mkdir()
    (out / "pilot.json").write_bytes(pilot_raw)
    (out / "confirm.json").write_bytes(confirm_raw)
    (out / "bindings.json").write_bytes(encode({"scope": "synthetic_fixture_bindings", "base": base, "cases": cases}))


if __name__ == "__main__":
    prior, binary, out = sys.argv[1:]
    prepare(prior, binary, Path(out))

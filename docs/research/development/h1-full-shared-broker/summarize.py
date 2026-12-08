"""Reconcile the complete grid and keep conditional preparation arithmetic separate."""

from collections import Counter
import json
from pathlib import Path
import sys


HERE = Path(__file__).resolve().parent


def summarize(root):
    contract = json.loads((HERE / "contract.json").read_bytes())
    oracle = contract["oracle"]
    shards = [json.loads((root / str(role) / "shard.json").read_bytes()) for role in contract["witness_omissions"]]
    profiles = [profile for shard in shards for profile in shard["profiles"]]
    crossed = [row for row in profiles if row["profile"]["first_loss_mask"] is not None]
    control, = [row for row in profiles if row["profile"]["first_loss_mask"] is None]
    keys = {(row["profile"]["registry"], row["profile"]["witness"], row["profile"]["first_loss_mask"]) for row in crossed}
    expected_keys = {(state["name"], witness, mask) for state in contract["registry"]
                     for witness in contract["witness_omissions"] for mask in contract["loss_masks"]}
    assert keys == expected_keys and len(keys) == len(crossed) == oracle["crossed_profiles"]
    counts = Counter(str(row["charges"]["candidate"]) for row in crossed)
    assert counts == oracle["candidate_counts_without_total_loss"]
    costs = [sum(row["charges"]["candidate"] + extra <= oracle["budget_cap"] for row in crossed) for extra in range(3)]
    assert costs == oracle["candidate_passes_for_hypothetical_extra_contacts_0_1_2"]
    for row in crossed:
        assert row["candidate_budget_pass"] == (row["profile"]["first_loss_mask"].bit_count() <= 2)
    assert control["charges"]["candidate"] == oracle["total_loss_candidate"] and not control["candidate_budget_pass"]
    assert sum(shard["old_paths_byte_matches"] for shard in shards) == 672
    cases = [root for profile in profiles for root in profile["roots"]]
    assert len(cases) == len(profiles) * oracle["root_sites"]
    return {"scope": contract["scope"], "crossed_profiles": len(crossed), "control_profiles": 1,
            "assigned_root_runs_per_comparison_path": len(cases), "comparison_source_and_grant_decisions": 3 * len(cases),
            "modern_schedule_equivalence_decisions": len(cases), "old_overlap_files_byte_identical": 672,
            "candidate_distribution": dict(counts), "budget_cap": oracle["budget_cap"],
            "candidate_passes_by_hypothetical_additional_charge": dict(zip((0, 1, 2), costs, strict=True)),
            "frozen_selective_by_registry": {state["name"]: state["expected_selective_contacts"] for state in contract["registry"]},
            "frozen_schedule_contacts_per_profile": oracle["schedule_contacts"],
            "total_loss": {"charges": control["charges"], "candidate_budget_pass": control["candidate_budget_pass"]},
            "frozen_schedule_phases": sum(row["frozen_schedule_invocations"] for row in cases),
            "frozen_selective_phases": sum(row["frozen_invocations"] for row in cases),
            "primary_profiles_credited": oracle["primary_profiles_credited"],
            "cells": [{**row["profile"], "charges": row["charges"], "candidate_budget_pass": row["candidate_budget_pass"]}
                      for row in crossed]}


if __name__ == "__main__":
    print(json.dumps(summarize(Path(sys.argv[1])), indent=2, sort_keys=True))

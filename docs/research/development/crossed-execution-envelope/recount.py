"""Recount hypothetical execution-cap coverage on the frozen public grid."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import sys
import tarfile


def key(row):
    item = row["key"]
    return item["registry"], item["erased_witness"], item["mask"]


def counts_for_cell(row, arms):
    meter = row["meter"]["requests"]
    allocation = row["allocation"]["rows"]
    bills = {request["id"]: request for request in meter}
    recipients = {event["request_id"]: event["beneficiaries"] for event in allocation}
    assert len(bills) == len(meter) == len(recipients) == len(allocation)
    assert bills.keys() == recipients.keys() and set(row["policy"]["arms"]) == set(arms)

    totals = Counter()
    by_kind = {arm: Counter() for arm in arms}
    preparation = 0
    for request_id, beneficiaries in recipients.items():
        event = bills[request_id]
        assert beneficiaries and len(beneficiaries) == len(set(beneficiaries))
        assert set(beneficiaries) <= set(arms) and event["payer"] in arms
        preparation += int(event["phase"] == "before_episode")
        for beneficiary in beneficiaries:
            totals[beneficiary] += 1
            by_kind[beneficiary][event["kind"]] += 1
    return totals, by_kind, preparation


def describe(cells, arms):
    return {arm: {"min": min(cell[arm] for cell in cells), "max": max(cell[arm] for cell in cells)} for arm in arms}


def run(contract, archive_path):
    assert sha256(archive_path.read_bytes()).hexdigest() == contract["archive_sha256"]
    with tarfile.open(archive_path) as archive:
        raw_inputs = {name: archive.extractfile(f"{name}.json").read() for name in ("plan", "oracle", "runs", "score")}
    runs = json.loads(raw_inputs["runs"])
    score = json.loads(raw_inputs["score"])
    for name in ("plan", "oracle", "runs"):
        assert sha256(raw_inputs[name]).hexdigest() == score[f"{name}_sha256"]
    assert runs["plan_sha256"] == score["plan_sha256"]

    input_cells = runs["cells"]
    score_cells = score["report"]["cells"]
    outcomes = {key(row): row for row in score_cells}
    expected_grid = set(product(contract["registry_states"], (1, 2, 3), range(16)))
    assert len(input_cells) == len(score_cells) == len(outcomes) == contract["expected_cells"] == len(expected_grid)
    assert set(outcomes) == {key(row) for row in input_cells} == expected_grid

    arms = contract["arms"]
    totals_by_key = {}
    preparation = 0
    unavailable_components = None
    for row in input_cells:
        identity = key(row)
        archived = outcomes[identity]
        totals, by_kind, prep = counts_for_cell(row, arms)
        preparation += prep
        assert totals == {arm: archived["arms"][arm]["charged"] for arm in arms}
        assert archived["disposition"] == "inconclusive"
        assert archived["primary"] == (identity[2].bit_count() <= contract["max_first_attachment_losses_in_primary"])
        totals_by_key[identity] = totals
        if identity[0] == "unavailable":
            if unavailable_components is None:
                unavailable_components = by_kind["frozen_r21"]
            assert by_kind["frozen_r21"] == unavailable_components

    primary = {k: totals for k, totals in totals_by_key.items() if outcomes[k]["primary"]}
    assert len(primary) == contract["expected_primary_cells"]
    assert score["report"]["primary_inconclusive"] == len(primary)
    cap_effects = {}
    for cap in contract["examined_integer_caps"]:
        cap_effects[str(cap)] = {
            "primary_traces_over_cap_by_arm": {arm: sum(cell[arm] > cap for cell in primary.values()) for arm in arms},
            "primary_profiles_with_any_arm_over_cap": sum(any(cell[arm] > cap for arm in arms) for cell in primary.values()),
        }
    return {
        "scope": contract["scope"],
        "source_head": contract["source_head"],
        "archive_sha256": contract["archive_sha256"],
        "cells": len(totals_by_key),
        "primary_cells": len(primary),
        "all_observed_cell_ranges": describe(totals_by_key.values(), arms),
        "primary_ranges_by_registry_state": {
            state: describe([counts for k, counts in primary.items() if k[0] == state], arms)
            for state in contract["registry_states"]
        },
        "recounted_before_episode_requests_across_all_cells": preparation,
        "frozen_r21_unavailable_components": unavailable_components,
        "minimum_cap_for_retained_primary_traces": max(max(cell.values()) for cell in primary.values()),
        "hypothetical_caps": cap_effects,
        "final_common_execution_ceiling": None,
    }


if __name__ == "__main__":
    contract_file, archive = map(Path, sys.argv[1:])
    print(json.dumps(run(json.loads(contract_file.read_bytes()), archive), indent=2, sort_keys=True))

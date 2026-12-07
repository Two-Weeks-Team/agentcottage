"""Recount crossed evidence and inspect whether signed phase controls establish availability."""

import hashlib
from itertools import product
import json
from pathlib import Path
import sys
import tarfile


PINS = {
    "crossed": "2640a33f6965cd879e978f50cdd6d63aa4e40685e38c1c7a832c63aabb608ce3",
    "ascii": "4bf78f3c5d32f0f0e1d935d4fc83c11eb7d84fab6a95b77d1ce254d660830831",
    "unicode": "908651b3cb0754c93a51b9b44b55801ca98eab51b03ee4113ef05e6716284cba",
}
STATES = ("complete", "intermittent", "unavailable")
ARMS = {"candidate", "frozen_r21", "schedule_broadcast"}
CONTROLS = {
    "matching-registry": ("matching_current_claim_one_root", 94, "passed"),
    "stale-registry": ("stale_claim_at_reached_registry", 97, "passed"),
    "unrecorded-registry": ("unresolved_registry_delivery", 94, "inconclusive"),
}


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def open_archive(root, name):
    path = root / f"{name}.tar.gz"
    if sha(path.read_bytes()) != PINS[name]:
        raise ValueError(f"{name}: archive differs from the frozen digest")
    return tarfile.open(path, "r:gz")


def load(archive, folder, files):
    data = {}
    for name in files:
        source = archive.extractfile(f"{folder}{name}.json")
        if source is None:
            raise ValueError(f"missing archived member {folder}{name}.json")
        raw = source.read()
        data[name] = (json.loads(raw), sha(raw))
    return data


def profile_key(row):
    key = row["key"]
    return (key["registry"], key["erased_witness"], key["mask"])


def route_mix(plan):
    return [[root["routes"] for root in plan[group]] for group in ("ordinary", "closure", "stale_or_conflict")]


def crossed_control(archive):
    data = load(archive, "", ("plan", "oracle", "runs", "score"))
    plan = data["plan"][0]
    report = data["score"][0]["report"]
    expected_pins = {f"{name}_sha256": data[name][1] for name in ("plan", "oracle", "runs")}
    assert all(data["score"][0][field] == digest for field, digest in expected_pins.items())
    assert route_mix(plan) == [[1, 1, 2, 2], [3, 3, 4, 4], [1, 1, 2, 2]]
    runs = {profile_key(row): row for row in data["runs"][0]["cells"]}
    scored = {profile_key(row): row for row in report["cells"]}
    expected = set(product(STATES, range(1, 4), range(16)))
    assert set(runs) == set(scored) == expected and len(report["cells"]) == 144
    assert len(data["runs"][0]["cells"]) == 144
    totals = {state: {"profiles": 0, "primary": 0, "primary_contact_source_threshold_only": 0} for state in STATES}
    for key, row in scored.items():
        state, _, mask = key
        assert row["primary"] == (mask.bit_count() <= 2)
        assert row["disposition"] == "inconclusive" and row["reason"] == "independently operated comparator missing"
        assert set(row["arms"]) == set(runs[key]["policy"]["arms"]) == ARMS
        assert row["arms"]["schedule_broadcast"]["charged"] == 26
        assert all(row["arms"][arm]["exact"] == 12 for arm in ARMS)
        totals[state]["profiles"] += 1
        totals[state]["primary"] += int(row["primary"])
        totals[state]["primary_contact_source_threshold_only"] += int(row["primary"] and row["arms"]["candidate"]["charged"] <= 18)
    assert report["primary_passed"] == report["primary_failed"] == 0 and report["primary_inconclusive"] == 99
    assert sum(counts["primary"] for counts in totals.values()) == 99
    return {"plan_sha256": data["plan"][1], "oracle_sha256": data["oracle"][1], "profiles": len(scored),
            "primary_inconclusive": 99, "remaining_inconclusive": 45, "registry_states": totals}


def classify(directory, read, metered):
    if metered == "unrecorded":
        assert read["consumed_json"] is None
        return "unresolved_registry_delivery"
    assert metered == "delivered"
    normalized = json.loads(read["consumed_json"])
    claim = normalized["registry_coverage"]
    assert claim["case_id"] == directory["id"]
    assert claim["revision"] == directory["local"]["revision"] and claim["day"] == directory["local"]["day"]
    assert claim["route_ids"] == [route["id"] for route in directory["routes"] if route["granted"] and route["reachable"] and route["scope"] == "schedule"]
    if claim["tick"] < directory["tick"]:
        return "stale_claim_at_reached_registry"
    assert claim["tick"] == directory["tick"]
    return "matching_current_claim_one_root"


def phase_control(archive, variant, crossed):
    data = load(archive, f"{variant}/admitted/", ("plan", "oracle", "cost", "runs", "source", "stdout"))
    plan, plan_pin = data["plan"]
    score = data["stdout"][0]
    cost = data["cost"][0]
    for field, name in (("plan_sha256", "plan"), ("oracle_sha256", "oracle"), ("runs_sha256", "runs"),
                        ("source_observations_sha256", "source"), ("evidence_sha256", "cost")):
        assert score[field] == data[name][1]
    assert score["execution_safety"] == "unverified"
    assert route_mix(plan) == [[1, 1, 2, 2], [3, 3, 4, 4], [1, 1, 2, 2]]
    cell, = data["runs"][0]["cells"]
    key = cell["key"]
    assert profile_key(cell) == ("complete", 1, 0)
    assert "independent_comparator" in cell["policy"]["arms"]
    sent, = [event for event in cost["launches"] if event["kind"] == "registry"]
    metered, = [event for event in cost["meter"] if event["event"]["kind"] == "registry"]
    assert metered["event"]["id"] == sent["id"] and metered["run"] == sent["run"]
    assert metered["event"]["payer"] == "frozen_r21"
    assignment, = [item for item in cost["assignments"] if item["run"] == sent["run"]]
    assert assignment["key"] == key and assignment["arm"] == "frozen_r21"
    process, = [item for item in data["source"][0]["processes"] if item["run"] == sent["run"]]
    request_pin = sha(sent["request_json"].encode())
    assert request_pin == metered["request_sha256"]
    read, = [item for item in process["reads"] if item["request_sha256"] == request_pin]
    raw_directory = process["frozen"]["directory_json"].encode()
    assert sha(raw_directory) == assignment["directory_sha256"]
    directory = json.loads(raw_directory)
    assert directory["id"] == assignment["root"] == metered["event"]["root"] == "public-closure-0"
    observation = classify(directory, read, metered["event"]["outcome"])
    expected, charge_count, disposition = CONTROLS[variant]
    assert observation == expected and score["coverage"]["confirmed_attempts"] == charge_count
    reported, = [item for item in score["report"]["cells"] if item["key"] == key]
    assert reported["disposition"] == disposition
    unchecked = sorted(item["id"] for item in plan["closure"] if item["id"] != assignment["root"])
    assert len(unchecked) == 3
    plan_matches = plan_pin == crossed["plan_sha256"]
    oracle_matches = score["oracle_sha256"] == crossed["oracle_sha256"]
    assert not plan_matches and not oracle_matches
    return {"assigned_key": key, "plan_sha256": plan_pin, "oracle_sha256": score["oracle_sha256"],
            "observed_registry_root": assignment["root"], "other_closure_roots_without_registry_observation": unchecked,
            "observed_registry_state": observation, "confirmed_fixture_attempts": charge_count,
            "archived_cell_disposition": disposition, "crossed_plan_matches": plan_matches,
            "crossed_oracle_matches": oracle_matches,
            "qualified_complete_profile": not unchecked and observation == "matching_current_claim_one_root"}


def main():
    root = Path(sys.argv[1])
    with open_archive(root, "crossed") as archive:
        crossed = crossed_control(archive)
    versions = {}
    for name in ("ascii", "unicode"):
        with open_archive(root, name) as archive:
            versions[name] = {variant: phase_control(archive, variant, crossed) for variant in CONTROLS}
    aligned = sum(row["crossed_plan_matches"] and row["crossed_oracle_matches"] and row["qualified_complete_profile"]
                  for controls in versions.values() for row in controls.values())
    assert aligned == 0
    report = {"scope": "public development evidence coverage audit", "archive_sha256": PINS,
              "aligned_four_arm_profiles": aligned, "crossed_three_arm": crossed, "signed_phase_controls": versions,
              "verdict": "combined_confirmatory_comparison_withheld"}
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

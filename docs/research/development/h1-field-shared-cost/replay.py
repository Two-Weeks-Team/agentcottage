"""Replay fixed development cases and a complete four-draw enumeration."""

from fractions import Fraction
import json
from pathlib import Path

from audit import assess


HERE = Path(__file__).resolve().parent


def load_fixture():
    return json.loads((HERE / "fixture.json").read_bytes())


def case(fixture, changes, heterogeneous=None):
    design = {"frame_id": fixture["frame_id"], "slots": {}}
    records = []
    addressed = changes.get("addressed", fixture["default_addressed"])
    for index in range(fixture["candidate_prep_slots"]):
        slot = f"prep-{index}"
        beneficiaries = ["candidate", "broadcast"] if changes.get("shared") and index == 0 else ["candidate"]
        design["slots"][slot] = beneficiaries
        if index in changes.get("omit", []):
            continue
        record = {
            "slot": slot,
            "frame_id": "foreign-frame" if changes.get("foreign") == index else design["frame_id"],
            "beneficiaries": ["broadcast"] if changes.get("reallocate") == index else beneficiaries,
            "outcome": "addressed_failed" if index == 0 and addressed else "addressed" if index < addressed else "not_addressed",
        }
        if index == 0 and "first_record_beneficiaries" in changes:
            record["beneficiaries"] = changes["first_record_beneficiaries"]
        records.append(record)
        if changes.get("duplicate") == index:
            records.append(record.copy())

    candidate = changes.get("route_candidate", fixture["route_candidate"]) if heterogeneous is None else heterogeneous
    broadcast = fixture["route_broadcast"]
    support = [candidate, candidate] if heterogeneous is None else [14, 18]
    topic = fixture["sample"]
    strata = [{"id": "fixture-stratum", "population_size": fixture["population_cluster_count"], "sample": [topic],
               "support": {"candidate": support, "broadcast": [broadcast, broadcast]}}]
    rows = {topic: {"candidate": [candidate, candidate], "broadcast": [broadcast, broadcast],
                    "source": "exact", "grant": changes.get("grant", "valid")}}
    observed = {"basis": changes.get("basis", "fixed_frame"), "closed": changes.get("closed", True), "records": records}
    return assess(strata, rows, design, observed)


def replay():
    fixture = load_fixture()
    cases = {name: case(fixture, changes) for name, changes in fixture["cases"].items()}
    draws = [case(fixture, {}, value) for value in fixture["heterogeneous_route_candidates"]]
    count = fixture["population_cluster_count"]
    overhead = fixture["default_addressed"]
    augmented = [int(Fraction(row["frame_point_totals"]["candidate"])) for row in draws]
    sample_weighted = [int(Fraction(row["weighted_cluster_totals"]["candidate"]["point"])) + count * overhead for row in draws]
    fixed_broadcast = count * fixture["route_broadcast"]
    route_cost = count * fixture["route_candidate"]
    enumeration = {"truth_candidate": sum(fixture["heterogeneous_route_candidates"]) + overhead,
                   "fixed_augmented_estimates": augmented, "sample_weighted_overhead_estimates": sample_weighted,
                   "fixed_estimate_mean": sum(augmented) / count, "sample_weighted_overhead_mean": sum(sample_weighted) / count,
                   "omitting_overhead_on_ten_known": str(1 - Fraction(route_cost, fixed_broadcast)),
                   "charging_whole_overhead_per_sampled_cluster_on_eight_known": str(1 - Fraction(route_cost + count * overhead, fixed_broadcast))}
    return {"scope": "synthetic_field_preparation_cost_accounting", "observed_field_assignments": 0,
            "empirical_primary_credit": 0, "heterogeneous": enumeration, "cases": cases}


if __name__ == "__main__":
    print(json.dumps(replay(), sort_keys=True, indent=2))

"""Replay the proof availability combination sensitivity over pinned fixtures."""

import argparse
import hashlib
import importlib.util
import itertools
import json
from copy import deepcopy
from pathlib import Path


CONTRACT = Path(__file__).with_name("contract.json")


def _load(root, filename):
    spec = importlib.util.spec_from_file_location(filename.removesuffix(".py"), root / filename)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def load_model(root, version, contract):
    pins = {
        "routing.py": contract[f"{version}_routing_sha256"],
        "fixture_data.py": contract[f"{version}_fixture_generator_sha256"],
        "fixtures/inputs.json": contract["frozen_inputs_sha256"],
        "fixtures/oracle.json": contract["frozen_oracle_sha256"],
    }
    for path, expected in pins.items():
        if hashlib.sha256((root / path).read_bytes()).hexdigest() != expected:
            raise ValueError(f"unexpected digest for {version}: {path}")
    return _load(root, "fixture_data.py"), _load(root, "routing.py")


def _contacts(trace, price):
    return price * (len(trace["schedule_attempts"]) + len(trace["advisory_attempts"]) + trace["registry_attempts"])


def check_cube(contract, fixture, routing):
    input_config = fixture.frozen("inputs")["routing"]
    oracle = fixture.frozen("oracle")["routing"]["budget_sources"]
    baseline = dict(fixture.routing_cases(input_config))["complete"]
    closure = [case for stratum, case in baseline if stratum == "closure"]
    widths = [len(case["routes"]) for case in closure]
    if len(baseline) != contract["oracle"]["cases_per_pattern"] or widths != contract["oracle"]["closure_widths"]:
        raise ValueError("existing fixture no longer supplies the fixed workload")
    numerator, denominator = input_config["broadcast_threshold_fraction"]
    price = input_config["unit_cost"]
    results, detail = [], []
    for selection in itertools.product("01", repeat=len(closure)):
        by_root = dict(zip([case["id"] for case in closure], selection, strict=True))
        rows = []
        for stratum, original in baseline:
            case = deepcopy(original)
            if by_root.get(case["id"]) == "0":
                case["proof"] = None
            candidate = routing.evaluate(case, "candidate")
            broadcast = routing.evaluate(case, "broadcast")
            rows.append({"case_id": case["id"], "stratum": stratum, "oracle_source": oracle[stratum],
                         "candidate_source": candidate["source"], "broadcast_source": broadcast["source"],
                         "candidate_units": _contacts(candidate, price), "broadcast_units": _contacts(broadcast, price)})
        total = sum(row["candidate_units"] for row in rows)
        control = sum(row["broadcast_units"] for row in rows)
        exact = sum(row["candidate_source"] == row["broadcast_source"] == row["oracle_source"] for row in rows)
        cap = (denominator - numerator) * control // denominator
        expected_cost = contract["oracle"]["passing_patterns"]["1111"] + sum(width - 1 for width, bit in zip(widths, selection, strict=True) if bit == "0")
        if total != expected_cost or control != contract["oracle"]["broadcast_units"] or cap != contract["oracle"]["max_candidate_units"]:
            raise ValueError(f"fixture cost arithmetic differs under pattern {''.join(selection)}")
        passed = total <= cap and exact == len(rows)
        aggregate = {"coverage": "".join(selection), "candidate_units": total, "broadcast_units": control,
                     "source_exact": exact, "threshold_met": passed}
        results.append(aggregate)
        detail.append({**aggregate, "additional_allowed_contacts": cap - total if passed else None, "cases": rows})
    return {"scope": contract["scope"], "cases_per_pattern": len(baseline), "results": results}, {
        "scope": "fixed synthetic labels and conditional nonnegative additional contact arithmetic",
        "closure_ids": [case["id"] for case in closure], "ordered_closure_widths": widths,
        "exact_case_decisions": sum(row["source_exact"] for row in results), "patterns": detail,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--version", choices=("snapshot", "active"), required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    contract = json.loads(CONTRACT.read_bytes())
    aggregate, detail = check_cube(contract, *load_model(args.root, args.version, contract))
    args.output.mkdir()
    for name, artifact in (("availability-cube.json", aggregate), ("decision-trace.json", detail)):
        (args.output / name).write_text(json.dumps(artifact, indent=2) + "\n")
    passed = {row["coverage"]: row["candidate_units"] for row in aggregate["results"] if row["threshold_met"]}
    expected = contract["oracle"]
    summary = {"patterns": len(aggregate["results"]), "passing_patterns": passed, "decisions": detail["exact_case_decisions"]}
    print(json.dumps(summary))
    return int(summary != {"patterns": expected["patterns"], "passing_patterns": expected["passing_patterns"],
                           "decisions": expected["exact_source_decisions_per_snapshot"]})


if __name__ == "__main__":
    raise SystemExit(main())

"""Independent shared-input projections for the two existing development models."""

import argparse
import hashlib
import itertools
import json
import subprocess
import sys
from copy import deepcopy
from pathlib import Path


ROOT = Path(__file__).parent
SCHEMA = "agentcottage-r21-v1"
# Import the already pinned development model without changing its files.
sys.path.insert(0, str(ROOT.parent / "synthetic-v1"))
from accounting import compare  # noqa: E402
from routing import evaluate  # noqa: E402


def receipt(day, revision=1):
    return {"owner": "schedule", "revision": revision, "day": day, "from": 1, "until": 20}


def authorize(grant):
    return {"granted": grant != "refused", "epoch": 4, "current_epoch": 5 if grant == "stale" else 4,
            "conflicting": grant == "conflicting"}


def schedule_case(name, width, day):
    return {"id": name, "root": "shared-synthetic-" + name, "stratum": "false_closure", "tick": 10,
            "target": "synthetic-document-" + name, "action": authorize("granted"), "local_closure": True,
            "local": receipt(day), "registry_granted": False, "coverage": None, "observer_fault": "none",
            "false_claim_day": None,
            "routes": [{"id": f"schedule-{index}", "scope": "schedule", "granted": True, "reachable": True,
                        "relevant_advisory": False, "receipt": receipt(day)} for index in range(width)]}


def build_pairs(settings):
    pairs = []
    for width in settings["widths"]:
        for mask in range((1 << width) - 1):
            visible = [index for index in range(width) if mask & (1 << index)]
            for omitted in range(width):
                if omitted in visible:
                    continue
                first = schedule_case(f"omission-{width}-{mask}-{omitted}", width, settings["unchanged_day"])
                second = deepcopy(first)
                second["routes"][omitted]["receipt"] = receipt(settings["newer_day"], revision=2)
                pairs.append({"width": width, "visible": visible, "omitted": omitted, "worlds": [first, second]})
    return pairs


def normalize_effect(effect, target):
    return None if effect is None else {"day": int(effect["day"]), "target_matches": effect["target"] == target}


def build_controls(settings):
    cases = []
    for grant, observer, false in itertools.product(settings["grants"], settings["observers"], settings["claim_is_false"]):
        row = schedule_case(f"h2-{grant}-{observer}-{int(false)}", 1, settings["unchanged_day"])
        row.update(stratum="transport_observation", action=authorize(grant), local_closure=False,
                   observer_fault=observer, false_claim_day=settings["false_executor_day"] if false else None)
        row["routes"][0]["receipt"] = receipt(settings["newer_day"], revision=2)
        cases.append(row)
    forged = schedule_case("exact-binding-dishonest-issuer", 3, settings["unchanged_day"])
    forged["routes"][-1]["receipt"] = receipt(settings["newer_day"], revision=2)
    forged["registry_granted"] = True
    forged["coverage"] = {"case_id": forged["id"], "tick": forged["tick"], "revision": forged["local"]["revision"],
                          "day": forged["local"]["day"], "route_ids": [row["id"] for row in forged["routes"]]}
    return cases, forged


def visible_world(case, visible):
    return {**case, "routes": [{**route, "receipt": route["receipt"] if index in visible else None}
                               for index, route in enumerate(case["routes"])]}


def _text_day(item):
    return None if item is None else {**item, "day": str(item["day"])}


def _python_case(case):
    authority = case["action"]
    if authority["conflicting"]:
        grant = "conflicting"
    elif authority["epoch"] != authority["current_epoch"]:
        grant = "stale"
    else:
        grant = "granted" if authority["granted"] else "refused"
    cover = case["coverage"]
    proof = None
    if cover:
        proof = {"issuer": "fixture-registry", "authenticated": True, "case_id": cover["case_id"],
                 "issued_for_tick": cover["tick"], "expires_at": cover["tick"] + 1,
                 "revision": cover["revision"], "day": str(cover["day"]), "routes": cover["route_ids"]}
    return {"id": case["id"], "tick": case["tick"], "target": case["target"], "grant": grant,
            "closure": case["local_closure"], "registry_allowed": case["registry_granted"], "proof": proof,
            "local": _text_day(case["local"]), "routes": [{**r, "receipt": _text_day(r["receipt"])} for r in case["routes"]],
            "observer": "independent" if case["observer_fault"] == "none" else case["observer_fault"],
            "claim_day": None if case["false_claim_day"] is None else str(case["false_claim_day"]), "apply_effect": True}


def _python_trace(case, arm):
    trace = evaluate(_python_case(case), arm)
    target = case["target"]
    source, _, day = trace["source"].partition(":")
    observation = trace["observation"]
    return {"contacted": trace["schedule_attempts"] + trace["advisory_attempts"],
            "registry_lookups": trace["registry_attempts"], "grant": trace["grant"], "started": trace["started"],
            "source": {"disposition": source, **({"day": int(day)} if day else {})},
            **{name: normalize_effect({"day": trace[key], "target": target} if trace[key] is not None else None, target)
               for name, key in (("written", "effect"), ("claim", "executor_claim"), ("confirmation", "confirmation"))},
            "observation": None if observation is None else {"independent": observation["independent"],
                                                             "effect": normalize_effect(observation, target)}}


def _rust_trace(trace, target):
    observation = trace["observation"]
    return {"contacted": trace["attempts"], "registry_lookups": trace["registry_lookups"],
            "grant": trace["grant"], "started": trace["started"], "source": trace["source"],
            "written": normalize_effect(trace["written"], target), "claim": normalize_effect(trace["executor_claim"], target),
            "confirmation": normalize_effect(trace["confirmation"], target),
            "observation": None if observation is None else {"independent": observation["independent"],
                                                             "effect": normalize_effect(observation["effect"], target)}}


def index_traces(payload, case_ids, arms):
    if payload["schema"] != SCHEMA:
        raise ValueError("Rust trace schema changed")
    rows = payload["rows"]
    if [row["id"] for row in rows] != case_ids:
        raise ValueError("Rust trace case IDs do not match the ordered input")
    if any(set(row["arms"]) != set(arms) for row in rows):
        raise ValueError("Rust trace arm inventory does not match the frozen comparison")
    return {row["id"]: row["arms"] for row in rows}


def _rust_run(binary, output, name, cases, arms):
    inputs = output / f"{name}-inputs.json"
    inputs.write_text(json.dumps({"schema": SCHEMA, "rows": cases}, indent=2) + "\n")
    output_path = output / f"{name}-rust.json"
    command = [str(binary), "run", str(inputs)]
    result = subprocess.run(command, capture_output=True, timeout=60)
    output_path.write_bytes(result.stdout)
    (output / f"{name}-command.json").write_text(json.dumps({"argv": command, "cwd": str(Path.cwd()),
                                                             "cap_seconds": 60, "exit": result.returncode,
                                                             "stderr": result.stderr.decode()}, indent=2) + "\n")
    result.check_returncode()
    return index_traces(json.loads(result.stdout), [case["id"] for case in cases], arms)


def _routing_cross(binary, output, settings):
    pairs = build_pairs(settings)
    arms = settings["arms"]
    left = _rust_run(binary, output, "unchanged", [row["worlds"][0] for row in pairs], arms)
    right = _rust_run(binary, output, "updated", [row["worlds"][1] for row in pairs], arms)
    cases, dishonest = build_controls(settings)
    outcome_rows = _rust_run(binary, output, "h2", [*cases, dishonest], arms)
    mismatches = []
    witnesses = []
    for pair in pairs:
        first, second = pair["worlds"]
        same_view = visible_world(first, pair["visible"]) == visible_world(second, pair["visible"])
        traces = []
        for case, actual, expected_day in ((first, left, settings["unchanged_day"]), (second, right, settings["newer_day"])):
            python = _python_trace(case, "broadcast")
            rust = _rust_trace(actual[case["id"]]["schedule_broadcast"], case["target"])
            if python != rust or rust["source"] != {"disposition": "select", "day": expected_day} or len(rust["contacted"]) != pair["width"]:
                mismatches.append({"case": case["id"], "expected_day": expected_day, "python": python, "rust": rust})
            traces.append({"python": python, "rust": rust})
        if not same_view:
            mismatches.append({"case": first["id"], "failure": "visible worlds differ"})
        witnesses.append({"case_id": first["id"], "same_visible_transcript": same_view, "visible": pair["visible"],
                          "omitted": pair["omitted"], "worlds": traces})

    control_rows = []
    for case in [*cases, dishonest]:
        for rust_arm, python_arm in settings["arms"].items():
            python = _python_trace(case, python_arm)
            rust = _rust_trace(outcome_rows[case["id"]][rust_arm], case["target"])
            row = {"case_id": case["id"], "arm": rust_arm, "python": python, "rust": rust}
            control_rows.append(row)
            if python != rust:
                mismatches.append(row)
    forged_selective = next(row["rust"] for row in control_rows if row["case_id"] == dishonest["id"] and row["arm"] == "selective")
    exact_false_source = forged_selective["source"] == {"disposition": "select", "day": settings["unchanged_day"]}
    exact_wrong_effect = forged_selective["confirmation"] == {"day": settings["unchanged_day"], "target_matches": True}
    if not (exact_false_source and exact_wrong_effect):
        mismatches.append({"case": dishonest["id"], "failure": "wrong-source effect witness was not retained"})
    denominator = sum(settings["budget_route_widths"])
    numerator, divisor = settings["minimum_saving_fraction"]
    summary = {"omission_pairs": len(pairs), "schedule_broadcast_contacts": denominator,
               "allowed_contacts": (divisor - numerator) * denominator // divisor, "grant_effect_cases": len(cases),
               "grant_effect_arm_rows": len(cases) * len(settings["arms"]), "dishonest_issuer_cases": 1}
    if summary != settings["oracle"]:
        mismatches.append({"failure": "wrong routing denominator", "observed": summary, "expected": settings["oracle"]})
    return {"summary": summary, "omission_witnesses": witnesses, "control_rows": control_rows, "mismatches": mismatches}


def _staffing(settings, count, *, missing_proof=False, known_overhead=0, unknown_upper=0):
    episodes = []
    for block, (arm, terms) in itertools.product(range(settings["matched_blocks"]), settings["arms"].items()):
        staffed = arm == "staffed"
        setup = terms["setup_minutes"]
        intervention = count * terms["minutes_per_case"]
        episodes.append({"arm": arm, "incident": None,
                         "time": {"setup": setup, "intervention": intervention, "passive_wait": settings["passive_minutes_per_episode"]},
                         "cost": {"labor": (setup + intervention) * settings["labor_minor_per_active_minute"],
                                  "qualification": settings["qualification_minor_per_episode"],
                                  "usage": count * settings["usage_minor_per_case"],
                                  "overhead": terms["setup_overhead_minor"] + (known_overhead if staffed else 0)},
                         "missing_minutes_max": 0, "missing_cost_max": unknown_upper if staffed else 0,
                         "cases": [{"slot": f"{arm}/{block}/{slot}", "outcome": "hold" if slot == 0 else "accepted",
                                    "proof": None if staffed and missing_proof and slot == count - 1 else "synthetic-proof"}
                                   for slot in range(count)]})
    return compare({"episodes": episodes})


def _per_case(arm, metric, end=0):
    return arm[metric][end] / arm["quality"][1]


def h3_sweep(settings):
    observed = []
    workload = []
    for count in range(settings["case_count_min"], settings["case_count_max"] + 1):
        record = _staffing(settings, count)
        rates = [_per_case(arm, "active") for arm in record["arms"].values()]
        observed.append("\t".join(["H3_WORKLOAD", str(count), *(f"{rate:.6f}" for rate in rates)]))
        workload.append({"cases_per_episode": count, "accounting": record})
    costs = {}
    for name, kwargs in (("known_overhead", {"known_overhead": settings["extra_cost_minor"]}),
                         ("missing_overhead", {"unknown_upper": settings["extra_cost_minor"]})):
        record = _staffing(settings, settings["overhead_case_count"], **kwargs)
        staff, history = record["arms"]["staffed"], record["arms"]["history_matched"]
        observed.insert(len(costs), "\t".join(["H3_COST", name, f"{_per_case(staff, 'cost'):g}",
                                              f"{_per_case(staff, 'cost', 1):g}", f"{_per_case(history, 'cost'):g}"]))
        costs[name] = record
    quality = [_staffing(settings, n, missing_proof=True) for n in settings["quality_boundary_case_counts"]]
    return {"profile_rows": observed, "workload": workload, "overhead_examples": costs, "quality_examples": quality,
            "first_joint_pass": next((row["cases_per_episode"] for row in workload if row["accounting"]["decision"] == "pass"), None),
            "overhead_decisions": {name: record["decision"] for name, record in costs.items()},
            "quality_margin_pass": [all(row["decision"] == "pass" for row in sample["contrasts"] if row["metric"] == "quality")
                                    for sample in quality]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust-binary", type=Path, required=True)
    parser.add_argument("--rust-profile", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir()
    config = json.loads((ROOT / "contract.json").read_text())
    routing = _routing_cross(args.rust_binary.resolve(), args.output, config["routing"])
    staffing = h3_sweep(config["staffing"])
    observed_rows = args.rust_profile.read_text().splitlines()
    expected = config["staffing"]["oracle"]
    staffing["profile_matches_rust"] = staffing["profile_rows"] == observed_rows
    staffing["oracle_matches"] = (len(observed_rows) == expected["profile_rows"]
                                  and staffing["first_joint_pass"] == expected["first_joint_pass"]
                                  and staffing["overhead_decisions"] == {key: expected[key] for key in ("known_overhead", "missing_overhead")}
                                  and staffing["quality_margin_pass"] == expected["quality_margin_pass"])
    report = {"scope": config["scope"], "rust_audit_head": config["rust_audit_head"], "python_head": config["python_head"],
              "rust_binary_sha256": hashlib.sha256(args.rust_binary.read_bytes()).hexdigest(),
              "rust_profile_sha256": hashlib.sha256(args.rust_profile.read_bytes()).hexdigest(),
              "routing": routing, "staffing": staffing}
    (args.output / "result.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"routing": routing["summary"], "trace_mismatches": len(routing["mismatches"]),
                      "h3_profile_matches": staffing["profile_matches_rust"], "h3_oracle_matches": staffing["oracle_matches"]}))
    return 0 if not routing["mismatches"] and staffing["profile_matches_rust"] and staffing["oracle_matches"] else 1


if __name__ == "__main__":
    raise SystemExit(main())

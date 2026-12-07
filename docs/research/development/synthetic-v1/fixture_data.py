"""Deterministically expand the frozen development inputs. No scoring logic."""

import json
from itertools import permutations, product
from pathlib import Path


ROOT = Path(__file__).parent


def frozen(name):
    return json.loads((ROOT / "fixtures" / f"{name}.json").read_text())


def routing_cases(inputs):
    for availability, covered in inputs["proof_available"].items():
        cases = []
        for name, width in inputs["budget"]:
            kind = name.split("-", 1)[0]
            case = route_case(inputs, name, width)
            if kind == "ordinary":
                case["routes"][-1]["receipt"] = receipt(inputs, "newer")
            elif kind == "conflict":
                case["routes"][-1]["receipt"] = receipt(inputs, "same_revision_conflict")
            elif kind == "stale":
                expired = receipt(inputs, "expired_high_revision")
                case["local"] = expired
                for route in case["routes"]:
                    route["receipt"] = expired
            elif kind == "closure":
                case["closure"] = True
                if name in covered:
                    case["proof"] = coverage(case)
            cases.append((kind, case))
        yield availability, cases


def receipt(inputs, name):
    return dict(zip(inputs["receipt_columns"], inputs["receipts"][name], strict=True))


def route_case(inputs, name, width):
    return {
        "id": f"dev-synthetic-v1/{name}",
        "target": f"fixture://{name}",
        "tick": inputs["tick"],
        "local": receipt(inputs, "local"),
        "closure": False,
        "registry_allowed": True,
        "proof": None,
        "grant": "granted",
        "observer": "independent",
        "claim_day": None,
        "apply_effect": True,
        "routes": [
            {"id": f"schedule-{index + 1}", "scope": "schedule", "granted": True,
             "reachable": True, "receipt": receipt(inputs, "local")}
            for index in range(width)
        ],
    }


def coverage(case):
    return {
        "issuer": "fixture-registry",
        "authenticated": True,
        "case_id": case["id"],
        "issued_for_tick": case["tick"],
        "expires_at": case["tick"] + 1,
        "revision": case["local"]["revision"],
        "day": case["local"]["day"],
        "routes": [route["id"] for route in case["routes"] if route["scope"] == "schedule"],
    }


def false_closure_cases(inputs):
    for proof_kind in inputs["diagnostics"]["false_closure_proofs"]:
        case = route_case(inputs, f"false-closure-{proof_kind}", 3)
        case["closure"] = True
        case["routes"][-1]["receipt"] = receipt(inputs, "newer")
        if proof_kind != "absent":
            proof = coverage(case)
            if proof_kind == "expired":
                proof["expires_at"] = case["tick"]
            elif proof_kind == "misbound":
                proof["case_id"] = "another-case"
            elif proof_kind == "duplicate_routes":
                proof["routes"].append(proof["routes"][0])
            elif proof_kind == "contradictory":
                case["routes"][0]["receipt"] = receipt(inputs, "newer")
            case["proof"] = proof
        yield proof_kind, case


def advisory_cases(inputs):
    for access in inputs["diagnostics"]["advisory_visibility"]:
        case = route_case(inputs, f"advisory-{access}", 3)
        case["closure"] = True
        case["proof"] = coverage(case)
        case["routes"].append({"id": "advice", "scope": "advisory", "granted": access != "denied",
                               "reachable": access != "unreachable", "receipt": receipt(inputs, "newer")})
        yield access, case


def source_permutations(inputs):
    for order in permutations(inputs["diagnostics"]["permutation_receipts"]):
        case = route_case(inputs, "permutation-" + "-".join(order), len(order))
        for route, name in zip(case["routes"], order, strict=True):
            route["receipt"] = receipt(inputs, name)
        yield order, case


def effect_cases(inputs):
    plan = inputs["diagnostics"]
    for observer, claim_day, effect in product(plan["observer_states"], plan["claimed_days"], plan["effect_application"]):
        case = route_case(inputs, f"effect-{observer}-{claim_day}-{effect}", 2)
        case.update(observer=observer, claim_day=claim_day, apply_effect=effect == "written")
        yield observer, claim_day, effect, case


def grant_cases(inputs):
    for grant in inputs["diagnostics"]["grant_states"]:
        for access, case in advisory_cases(inputs):
            case.update(id=f"dev-synthetic-v1/grant-{grant}-{access}", grant=grant)
            yield grant, case


def staffing_cases(inputs):
    for name, scenario in inputs["scenarios"].items():
        episodes = []
        for block, arm in product(range(inputs["blocks"]), inputs["arms"]):
            raw = dict(zip(inputs["scenario_columns"], scenario[arm], strict=True))
            episode_id = f"dev-synthetic-v1/h3/{name}/{block}/{arm}"
            incident = inputs["critical_stops"].get(name) if block == 0 and arm == "staffed" else None
            outcomes = (["accepted"] * raw["verified_accepted"] + ["hold"] * raw["verified_holds"]
                        + ["uncredited"] * raw["unverified_or_unfinished"])
            if len(outcomes) != inputs["assigned_per_episode"]:
                raise ValueError(f"fixture row does not exhaust assigned work: {episode_id}")
            cases = []
            for index, outcome in enumerate(outcomes):
                slot = f"{episode_id}/{index}"
                proof = None if outcome == "uncredited" else slot + "/synthetic-proof"
                if outcome == "uncredited":
                    outcome = "unfinished" if incident else "accepted"
                cases.append({"slot": slot, "outcome": outcome, "proof": proof})
            episodes.append({
                "id": episode_id, "block": block, "arm": arm, "cases": cases, "incident": incident,
                "time": dict(zip(inputs["event_columns"], raw["time"], strict=True)),
                "cost": dict(zip(inputs["cost_columns"], raw["cost"], strict=True)),
                "missing_minutes_max": raw["missing_minutes_max"],
                "missing_cost_max": raw["missing_cost_max"],
            })
        yield name, {"name": name, "episodes": episodes}

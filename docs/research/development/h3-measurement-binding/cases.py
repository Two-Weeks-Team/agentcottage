"""Fixed synthetic mutations; the expected outcomes live in the literal oracle."""
import copy
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent


def fixture(name):
    return json.loads((ROOT / f"{name}.json").read_text(encoding="utf-8"))


def fixture_hash(value):
    raw = json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":"))
    return hashlib.sha256(raw.encode("utf-8")).hexdigest()


def case_inputs(name):
    bundle = fixture("fixture")
    pins = fixture("pins")
    capture = bundle["capture"]
    projection = bundle["projection"]
    sources = capture["episodes"]

    match name:
        case "baseline":
            pass
        case "dropped_recovery":
            projection["s"]["active"]["rows"].pop()
        case "substituted_duration":
            projection["h"]["active"]["rows"][0]["end"] = 69000
        case "erased_cost_uncertainty":
            projection["s"]["cost"].update(complete=True, missing_upper=0)
        case "claimed_zero_without_capture":
            projection["c"] = {"cost": copy.deepcopy(projection["h"]["cost"])}
        case "withheld_zero_receipt":
            del projection["h"]["cost"]
        case "same_missing_endpoint":
            del projection["h"]["cost"]
            del sources["h"]["cost"]
        case "observed_zero_with_unknown_remainder":
            for cost in (sources["h"]["cost"], projection["h"]["cost"]):
                cost.update(complete=False, missing_upper=15)
        case "repinned_wrong_recorder":
            sources["s"]["cost"]["recorder"] = "clock-fixture"
        case "repinned_wrong_episode":
            sources["s"]["cost"]["episode"] = "h"
        case "repinned_estimated_cost":
            for cost in (sources["s"]["cost"], projection["s"]["cost"]):
                cost["rows"][0]["basis"] = "estimate"
        case "repinned_partial_without_upper":
            for cost in (sources["h"]["cost"], projection["h"]["cost"]):
                cost.update(complete=False)
        case "wrong_capture_pin":
            pins["capture"] = "0" * 64
        case "wrong_assignment_pin":
            pins["assignment"] = "0" * 64
        case "repinned_other_assignment":
            capture["assignment_sha256"] = "0" * 64
        case "repinned_operator_as_ledger":
            bundle["assignment"]["recorders"]["cost"] = "operator-s"
            pins["assignment"] = fixture_hash(bundle["assignment"])
            capture["assignment_sha256"] = pins["assignment"]
            for episode in sources.values():
                episode["cost"]["recorder"] = "operator-s"
        case "unassigned_episode":
            projection["outside"] = copy.deepcopy(projection["h"])
        case "unassigned_endpoint":
            projection["h"]["quota"] = copy.deepcopy(projection["h"]["cost"])
        case _:
            raise ValueError(name)
    if name.startswith("repinned_") or name in {
        "same_missing_endpoint",
        "observed_zero_with_unknown_remainder",
    }:
        pins["capture"] = fixture_hash(capture)
    return bundle, pins

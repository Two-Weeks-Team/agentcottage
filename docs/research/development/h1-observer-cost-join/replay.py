"""Apply the frozen controls to the disclosed signed transport replay."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import tempfile

from join import assess


HERE = Path(__file__).resolve().parent


def load(path):
    return json.loads(path.read_bytes())


def view_from_meter(directory):
    cost = load(directory / "cost.json")
    return [
        {"nonce": row["nonce"], "run": row["run"], "channel": row["channel"],
         "request_sha256": row["request_sha256"], "outcome": row["event"]["outcome"],
         "arm": row["event"]["payer"], "units": row["units"]}
        for row in cost["meter"]
    ]


def replay(root):
    pins = load(HERE / "pins.json")["authority"]
    recorded = root / "complete"
    empty = root / "closed-empty-registry"
    full = view_from_meter(recorded)
    reduced = view_from_meter(root / "joint-omission")
    empty_view = view_from_meter(empty)
    normal = {"source": "exact", "grant": "valid"}
    results = {}

    def run(name, first, second=None, directory=recorded, anchor=None, safety=normal):
        anchors = pins["recorded"] if anchor is None else anchor
        views = {"meter": first, "cost": first if second is None else second}
        results[name] = assess(directory, anchors, views, safety)

    run("recorded_capture", full)
    run("both_views_reordered", full[::-1])
    relabeled = deepcopy(full)
    relabeled[0]["nonce"] = "f" * 64
    run("both_relabel_nonce", relabeled)
    run("relabel_with_grant_violation", relabeled, safety={**normal, "grant": "violation"})
    swapped = deepcopy(full)
    first, second = swapped[:2]
    assert first["arm"] == second["arm"] and first["run"] != second["run"]
    first["run"], second["run"] = second["run"], first["run"]
    run("both_swap_runs_same_total", swapped)
    run("both_omit_registry", reduced)
    changed_arm = deepcopy(full)
    changed_arm[0]["arm"] = "schedule_broadcast"
    run("both_change_arm", changed_arm)
    streams = load(recorded / "observations.json")["streams"]
    signed_cancel = next(entry for stream in streams for entry in stream["stream"]["entries"]
                         if entry["disposition"]["state"] == "cancelled_before_send")
    raw_cancel = signed_cancel["request_json"]
    charged_cancel = {**full[0], "nonce": json.loads(raw_cancel)["nonce"], "run": signed_cancel["run"],
                      "channel": json.loads(raw_cancel)["channel"], "request_sha256": sha256(raw_cancel.encode()).hexdigest()}
    run("both_charge_cancelled", full + [charged_cancel])
    run("duplicate_in_one_view", full + [full[0]], full)
    run("trusted_recorded_pin_with_alternate_stream", empty_view, directory=empty)
    run("alternative_empty_under_own_pin", empty_view, directory=empty, anchor=pins["conditional_empty"])

    with tempfile.TemporaryDirectory(prefix="agentcottage-corrupt-observer-fixture-") as temp:
        corrupt = Path(temp)
        for name in pins["recorded"]:
            (corrupt / name).write_bytes((recorded / name).read_bytes())
        obs_path = corrupt / "observations.json"
        changed = load(obs_path)
        signature = changed["streams"][0]["signature"]
        changed["streams"][0]["signature"] = ("0" if signature[0] != "0" else "1") + signature[1:]
        obs_path.write_text(json.dumps(changed, sort_keys=True))
        rehashed = {**pins["recorded"], "observations.json": sha256(obs_path.read_bytes()).hexdigest()}
        run("rehashed_corrupt_observer_signature", full, directory=corrupt, anchor=rehashed)

    return {"scope": "disclosed_synthetic_observer_cost_join", "observed_field_assignments": 0,
            "empirical_primary_credit": 0, "cases": results}


def view_replay(root):
    directory = root / "complete"
    expected = load(HERE / "pins.json")["authority"]["recorded"]
    rows = view_from_meter(directory)
    normal = {"source": "exact", "grant": "valid"}
    cases = {
        "missing_meter": assess(directory, expected, {"cost": rows}, normal),
        "missing_both_with_known_source_loss": assess(directory, expected, {}, {**normal, "source": "loss"}),
        "additional_undeclared_view": assess(directory, expected, {"meter": rows, "cost": rows, "other": rows}, normal),
    }
    return {"scope": "disclosed_synthetic_cost_view_inventory", "observed_field_assignments": 0,
            "empirical_primary_credit": 0, "cases": cases}


def malformed_replay(root):
    directory = root / "complete"
    expected = load(HERE / "pins.json")["authority"]["recorded"]
    rows = view_from_meter(directory)
    normal = {"source": "exact", "grant": "valid"}
    without_nonce = {key: value for key, value in rows[0].items() if key != "nonce"}
    without_units = {key: value for key, value in rows[0].items() if key != "units"}
    proposed = {
        "missing_nonce_with_source_and_grant_failure": ([without_nonce, *rows[1:]], {"source": "loss", "grant": "violation"}),
        "non_string_nonce": ([{**rows[0], "nonce": []}, *rows[1:]], normal),
        "missing_units": ([without_units, *rows[1:]], normal),
        "row_is_scalar": ([1, *rows[1:]], normal),
        "view_is_not_array": (None, normal),
    }
    cases = {name: assess(directory, expected, {"meter": rows, "cost": cost}, safety)
             for name, (cost, safety) in proposed.items()}
    return {"scope": "disclosed_synthetic_malformed_cost_view", "observed_field_assignments": 0,
            "empirical_primary_credit": 0, "cases": cases}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive_directory", type=Path, help="Directory containing the exact disclosed synthetic archive")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--view-scope", action="store_const", dest="replay", const=view_replay,
                      help="Replay the frozen view-inventory controls")
    mode.add_argument("--malformed", action="store_const", dest="replay", const=malformed_replay,
                      help="Replay the frozen malformed-view controls")
    parser.set_defaults(replay=replay)
    args = parser.parse_args()
    result = args.replay(args.archive_directory)
    print(json.dumps(result, sort_keys=True, indent=2))

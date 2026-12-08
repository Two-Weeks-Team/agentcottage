"""Replay the frozen synthetic cases and preserve each disposition."""

from copy import deepcopy
import json
from pathlib import Path

from audit import assess


HERE = Path(__file__).resolve().parent
TERMINAL_KEYS = ("request_sha256", "attempt", "route", "preparation")
OBSERVATION_KEYS = ("preparation", "nonce", "epoch", "journal_generation", "baseline_sha256")


def cases():
    fixture = json.loads((HERE / "fixture.json").read_bytes())
    scope = fixture["scope"]
    for name, changes in fixture["cases"].items():
        controls = deepcopy(fixture["baseline"])
        controls["terminal"].update({name: scope[name] for name in TERMINAL_KEYS})
        controls["observation"].update({name: scope[name] for name in OBSERVATION_KEYS})
        for key, value in changes.items():
            if isinstance(value, dict):
                controls[key].update(value)
            else:
                controls[key] = value
        yield name, scope, controls


def replay():
    outcomes = {name: assess(scope, record) for name, scope, record in cases()}
    return {"scope": "m2_offline_closure_synthetic_fixture", "live_device_observations": 0,
            "empirical_primary_credit": 0, "starts_issued": 0, "cases": outcomes}


if __name__ == "__main__":
    print(json.dumps(replay(), sort_keys=True, indent=2))

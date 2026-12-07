"""Emit deterministic fixture input pins and the registry condition dispositions."""

import json

from registry_condition import verify
from test_registry_condition import CONTRACT, build, hash_object


def main():
    results = {}
    for name, case in CONTRACT["cases"].items():
        arguments = build(name, case["state"])
        _, inventory_pin, roster, inventory, meter, observer = arguments
        observed = verify(*arguments)
        assert [observed[field] for field in CONTRACT["oracle_fields"]] == case["expected"]
        results[name] = {"assigned_state": case["state"], "expected_inventory_sha256": inventory_pin,
                         "role_roster_sha256": hash_object(roster), "custody_sha256": hash_object(inventory),
                         "meter_sha256": hash_object(meter), "observer_sha256": hash_object(observer),
                         "result": observed}
    print(json.dumps({"scope": CONTRACT["scope"], "contract_sha256": hash_object(CONTRACT),
                      "fixture_count": len(results), "cases": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

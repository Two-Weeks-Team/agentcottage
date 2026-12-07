from copy import deepcopy
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import sys
import tarfile


BINARY_SHA = "9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83"
BRIDGE_SHA = "c5a959ecf2d45f0e7468644a724823a67c9937cf70f306263dadc6e92f4e2dbe"
ARCHIVE_SHA = "773dda8ace89dddf065937e7e026244c0e949707b4feabb7ad797d1fe856ae0a"
PROCESSES_SHA = "f6bca5b7a1ad8fff98dffd928402a76cd7ca65a0c717e13bfab5855550fdfa6e"
CLOSURE_WIDTHS = (3, 3, 4, 4)


def digest(raw):
    return sha256(raw).hexdigest()


def json_line(document):
    return (json.dumps(document, sort_keys=True, separators=(",", ":")) + "\n").encode()


def read_controls(archive):
    assert digest(archive.read_bytes()) == ARCHIVE_SHA
    with tarfile.open(archive, "r:gz") as package:
        raw = package.extractfile("baseline-processes.json").read()
    assert digest(raw) == PROCESSES_SHA
    cases = {}
    for row in json.loads(raw):
        if row["arm"] != "schedule_broadcast":
            continue
        assert row["completed"] and not row["mismatches"]
        case, = json.loads(row["invocations"][-1]["input_json"])["rows"]
        assert case["coverage"] is None
        routes = case["routes"]
        assert all(route["granted"] and route["reachable"] and route["scope"] == "schedule" for route in routes)
        assert all(route["receipt"] is not None for route in routes)
        cases[row["root"]] = case
    assert len(cases) == 12
    for kind, widths in (("ordinary", (1, 1, 2, 2)), ("closure", CLOSURE_WIDTHS), ("held", (1, 1, 2, 2))):
        for index, width in enumerate(widths):
            case = cases[f"public-{kind}-{index}"]
            assert len(case["routes"]) == width
            assert case["local_closure"] == (kind == "closure")
    return cases


def inquiry_source(root):
    if root.startswith("public-held-"):
        return {"disposition": "hold_conflict"}
    return {"disposition": "select", "day": 80}


def registry_reply(case, missing, missing_outcome):
    if missing:
        if missing_outcome == "empty":
            return {"status": "delivered", "body": None}
        return {"status": "timeout"}
    local = case["local"]
    assert local["from"] <= case["tick"] < local["until"]
    assert all(route["receipt"] == local for route in case["routes"])
    return {"status": "delivered", "body": {"case_id": case["id"], "tick": case["tick"],
                                           "revision": local["revision"], "day": local["day"],
                                           "route_ids": [route["id"] for route in case["routes"]]}}


def replay_case(bridge, binary, root, case, arm, mask, missing_outcome):
    directory = deepcopy(case)
    for key in ("coverage", "observer_fault", "false_claim_day"):
        directory.pop(key)
    receipts = {route["id"]: route.pop("receipt") for route in directory["routes"]}
    closure = case["local_closure"]
    missing = closure and bool(mask & (1 << int(root.rsplit("-", 1)[1])))
    exchanges = []

    def dispatch(kind, endpoint):
        if kind == "registry":
            assert endpoint == "registry" and closure and case["registry_granted"]
            response = registry_reply(case, missing, missing_outcome)
        else:
            assert kind == "schedule" and endpoint in receipts
            response = {"status": "delivered", "body": receipts[endpoint]}
        exchanges.append({"endpoint": endpoint, "kind": kind, "reply": response})
        return response

    result = bridge.project(binary, directory, arm, dispatch)
    assert result["error"] is None, (root, arm, mask, result)
    startup = result["phases"][0]["input"]
    assert startup["coverage"] is None and all(route["receipt"] is None for route in startup["routes"])
    uses_registry = arm == "selective" and closure
    expected_endpoints = ["registry"] if uses_registry else []
    if not uses_registry or missing:
        expected_endpoints.extend(receipts)
    assert [event["endpoint"] for event in exchanges] == expected_endpoints, (root, arm, mask, exchanges)
    assert [row["endpoint"] for row in result["requests"]] == expected_endpoints
    if uses_registry:
        assert result["requests"][0]["outcome"] == (missing_outcome if missing else "delivered")
    assert result["inquiry"]["registry_lookups"] == uses_registry
    assert result["inquiry"]["grant"] == "granted"
    assert result["inquiry"]["source"] == inquiry_source(root), (root, arm, mask, result["inquiry"])
    assert all(phase["exit"] == 0 for phase in result["phases"])
    return {"root": root, "arm": arm, "charged_contacts": len(exchanges), "exchanges": exchanges, **result}


def main():
    binary, bridge_path, archive, output = (Path(arg).resolve() for arg in sys.argv[1:])
    assert digest(binary.read_bytes()) == BINARY_SHA and digest(bridge_path.read_bytes()) == BRIDGE_SHA
    spec = importlib.util.spec_from_file_location("frozen_bridge", bridge_path)
    bridge = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(bridge)
    cases = read_controls(archive)
    output.mkdir()
    summaries = []
    with (output / "traces.jsonl").open("wb") as trace:
        for mask, loss in [*((mask, "timeout") for mask in range(16)), (5, "empty")]:
            rows = [replay_case(bridge, binary, root, case, arm, mask, loss)
                    for root, case in cases.items() for arm in ("selective", "schedule_broadcast")]
            for row in rows:
                trace.write(json_line({"mask": mask, "missing_registry_outcome": loss, **row}))
            selective = sum(row["charged_contacts"] for row in rows if row["arm"] == "selective")
            broadcast = sum(row["charged_contacts"] for row in rows if row["arm"] == "schedule_broadcast")
            width_lost = sum(width for index, width in enumerate(CLOSURE_WIDTHS) if mask & (1 << index))
            assert selective == 16 + width_lost and broadcast == 26
            summaries.append({"mask": mask, "missing_registry_outcome": loss,
                              "frozen_r21": selective, "schedule_broadcast": broadcast,
                              "registry_contacts": 4, "source_exact_per_arm": 12,
                              "under_30_percent_reduction_cap": selective <= 18,
                              "child_invocations": sum(len(row["phases"]) for row in rows)})
    digest_traces = digest((output / "traces.jsonl").read_bytes())
    summary = {"scope": "disclosed synthetic direct-registry sensitivity only",
               "control_roots": len(cases), "frozen_binary_sha256": BINARY_SHA, "bridge_sha256": BRIDGE_SHA,
               "input_archive_sha256": ARCHIVE_SHA, "traces_sha256": digest_traces, "profiles": summaries}
    (output / "summary.json").write_bytes(json_line(summary))


if __name__ == "__main__":
    main()

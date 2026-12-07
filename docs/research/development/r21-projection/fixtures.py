from copy import deepcopy
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ORACLE = json.loads((HERE / "oracle.json").read_bytes())


def pinned(path, expected):
    content = path.read_bytes()
    if hashlib.sha256(content).hexdigest() != expected:
        raise RuntimeError(f"R2.1 development artifact differs from pin: {path}")
    return content


def reference(archive):
    research = archive / "docs/research"
    cases = json.loads(pinned(research / "r2/development/cases.json", ORACLE["development_inputs_sha256"]))
    traces = json.loads(pinned(research / "evidence/v21/r21-development-traces.json", ORACLE["historical_trace_sha256"]))
    return cases["rows"], {row["id"]: row["arms"] for row in traces["rows"]}


def split_fixture(case):
    directory = deepcopy(case)
    directory.pop("coverage")
    directory.pop("observer_fault")
    directory.pop("false_claim_day")
    replies = {"registry": {"status": "delivered", "body": case["coverage"]}}
    for route in directory["routes"]:
        receipt = route.pop("receipt")
        outcome = {"status": "delivered", "body": receipt} if receipt is not None else {"status": "unavailable"}
        replies[route["id"]] = outcome
    return directory, replies


def control_fixtures(case):
    for name in ORACLE["controls"]:
        directory, replies = split_fixture(case)
        coverage = {"case_id": case["id"], "tick": 10, "day": 72, "revision": 1,
                    "route_ids": [ORACLE["schedule_endpoint"]]}
        registry = ORACLE["registry_endpoint"]
        route = ORACLE["schedule_endpoint"]
        if name in {"valid_coverage", "malformed_uncontacted", "expired_registry"}:
            if name == "expired_registry":
                coverage["tick"] = 9
            replies[registry] = {"status": "delivered", "body": coverage}
        if name in {"malformed_uncontacted", "malformed_contacted"}:
            replies[route] = {"status": "delivered", "body": {"malformed": True}}
        if name == "registry_timeout":
            replies[registry] = {"status": "timeout"}
        if name == "timed_out_route":
            replies[route] = {"status": "timeout"}
        if name == "complete_empty_route":
            replies[route] = {"status": "delivered", "body": None}
        if name == "action_refused":
            directory["action"]["granted"] = False
        yield name, directory, replies

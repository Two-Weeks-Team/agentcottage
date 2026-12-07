"""Public development bridge for the unchanged R2.1 inquiry policy."""


from copy import deepcopy
import hashlib
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


SCHEMA = "agentcottage-r21-v1"
ARMS = {"selective", "schedule_broadcast", "unversioned_source", "executor_claim"}
INQUIRY = ("grant", "source", "registry_lookups", "attempts")


def run_case(binary, case):
    manifest = {"schema": SCHEMA, "rows": [case]}
    data = json.dumps(manifest, sort_keys=True, separators=(",", ":")).encode() + b"\n"
    with TemporaryDirectory(prefix="agentcottage-r21-slice.") as folder:
        Path(folder, "case.json").write_bytes(data)
        command = [str(Path(binary).resolve()), "run", "case.json"]
        try:
            run = subprocess.run(command, cwd=folder, env={}, capture_output=True, timeout=5)
        except subprocess.TimeoutExpired:
            return 124, "frozen policy timed out", None, hashlib.sha256(data).hexdigest()
    response = json.loads(run.stdout)["rows"][0] if run.returncode == 0 else None
    return run.returncode, run.stderr.decode().strip(), response, hashlib.sha256(data).hexdigest()


def route_allowed(route, arm):
    return (route["granted"] and route["reachable"] and
            (route["scope"] == "schedule" or (arm == "selective" and route["relevant_advisory"])))


def project(binary, directory, arm, dispatch):
    if arm not in ARMS:
        raise ValueError("unknown frozen arm")
    if {"coverage", "observer_fault", "false_claim_day"} & directory.keys() or any(
        "receipt" in route for route in directory["routes"]
    ):
        raise ValueError("directory contains case-scoped response or fault data")
    case = deepcopy(directory)
    case.update(coverage=None, observer_fault="none", false_claim_day=None)
    for route in case["routes"]:
        route["receipt"] = None

    result = {"requests": [], "phases": [], "inquiry": None, "error": None}

    def invoke(phase):
        code, stderr, row, pin = run_case(binary, case)
        trace = {field: row["arms"][arm][field] for field in INQUIRY} if row is not None else None
        result["phases"].append({"phase": phase, "input": deepcopy(case), "input_sha256": pin,
                                 "exit": code, "stderr": stderr, "inquiry": trace})
        if code:
            result["error"] = "frozen policy failed"
        return trace

    def obtain(kind, endpoint):
        calls = result["requests"]
        request = {"sequence": len(calls) + 1, "kind": kind, "endpoint": endpoint, "outcome": "unrecorded"}
        calls.append(request)
        try:
            reply = dispatch(kind, endpoint)
        except (KeyError, OSError):
            return None
        if isinstance(reply, dict):
            if reply.get("status") == "delivered" and reply.keys() == {"status", "body"}:
                request["outcome"] = "empty" if reply["body"] is None else "delivered"
                return reply["body"]
            if reply.get("status") in ("timeout", "unavailable") and reply.keys() == {"status"}:
                request["outcome"] = reply["status"]
                return None
        request["outcome"] = "invalid"
        result["error"] = "invalid broker reply"
        return None

    plan = invoke("directory")
    if plan is None:
        return result
    initial_grant = plan["grant"]
    registry = plan["registry_lookups"]
    if registry not in (0, 1) or (registry and (not case["registry_granted"] or initial_grant != "granted")):
        result["error"] = "invalid registry plan"
        return result
    if registry:
        case["coverage"] = obtain("registry", "registry")
        if result["error"] is not None:
            return result
        plan = invoke("registry")
        if plan is None:
            return result
        if plan["grant"] != initial_grant or plan["registry_lookups"] != registry:
            result["error"] = "registry reply changed the authorization plan"
            return result

    calls = plan["attempts"]
    allowed = [route for route in case["routes"] if route_allowed(route, arm)]
    if calls and (initial_grant != "granted" or calls != [route["id"] for route in allowed]):
        result["error"] = "invalid route plan"
        return result
    if calls:
        for route in allowed:
            route["receipt"] = obtain(route["scope"], route["id"])
            if result["error"] is not None:
                return result
        outcome = invoke("routes")
        if outcome is None:
            return result
        if any(outcome[key] != plan[key] for key in ("grant", "registry_lookups", "attempts")):
            result["error"] = "route replies changed the authorization plan"
            return result
        plan = outcome
    result["inquiry"] = plan
    return result

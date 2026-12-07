"""Reconcile exact public captures and exercise re-pinned substitutions."""

from copy import deepcopy
from hashlib import sha256
from pathlib import Path
import json
import subprocess
import sys
import tarfile

DEV = Path("docs/research/development")
ARCHIVE = DEV / "stage1-batch-delivery/first.tar.gz"
ORACLE_ARCHIVE = DEV / "stage1-batch-preparation/first.tar.gz"
COMMAND = "audit-h1-batch-delivery-development"


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def digest(data):
    return sha256(data).hexdigest()


def load(mode, oracle):
    label = f"1/15-{mode}"
    with tarfile.open(ARCHIVE, "r:gz") as archive:
        def read(name):
            return archive.extractfile(f"{label}/{name}").read()

        trust = archive.extractfile("1/trust.json").read()
        batch = read("preparation-input.json")
        preparation_request = read("preparation-request.json")
        assignments, cases = [], []
        for row in json.loads(oracle)["rows"]:
            case = row["root"]
            records = {arm: json.loads(read(f"{case}-{arm}.json")) for arm in ("candidate", "schedule_broadcast")}
            start = json.loads(records["candidate"]["startup"])
            assignments.append({"case_id": case, "directory_sha256": digest(start["directory_json"].encode()),
                                "preload_sha256": digest(start["preloaded_json"].encode())})
            cases.append({"case_id": case, **records})

        request_pin = digest(preparation_request)
        request = json.loads(preparation_request)
        plan = {"schema": "agentcottage.h1.batch-delivery-plan.v1", "oracle_sha256": digest(oracle),
                "batch_sha256": digest(batch), "witness_trust_sha256": digest(trust),
                "preparation_request_sha256": request_pin, "broadcast_contacts": 26,
                "cases": assignments}
        capture = {"schema": "agentcottage.h1.batch-delivery-capture.v1", "trust_json": trust.decode(),
                   "batch_json": batch.decode(), "preparation_request_json": preparation_request.decode(),
                   "preparation_stdout": read("preparation-stdout.json").decode(),
                   "preparation_stderr": read("preparation-stderr.log").decode(),
                   "preparation_exit": int(read("preparation-exit.txt")), "cases": cases}
        transport = {"schema": "agentcottage.h1.batch-delivery-transport.v1", "attempts": [
            {"request_sha256": request_pin, "endpoint": request["endpoint"], "payer": request["payer"],
             "units": 1, "delivered": capture["preparation_exit"] == 0}
        ]}
        return plan, capture, transport


def invoke(binary, output, inputs, oracle, error=None):
    output.mkdir()
    argv = [str(binary), COMMAND]
    for name, raw in zip(("plan", "capture", "transport", "oracle"), (*map(encode, inputs), oracle)):
        file = output / f"{name}.json"
        file.write_bytes(raw)
        argv.extend((str(file), digest(raw)))
    result = subprocess.run(argv, capture_output=True, timeout=15, check=False)
    (output / "stdout.json").write_bytes(result.stdout)
    (output / "stderr.log").write_bytes(result.stderr)
    (output / "exit.txt").write_bytes(f"{result.returncode}\n".encode())
    if error:
        assert result.returncode == 2 and not result.stdout and error.encode() in result.stderr, result.stderr
        return
    assert result.returncode == 0 and not result.stderr, (result.returncode, result.stderr[:250])
    return json.loads(result.stdout)


def main():
    binary, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    with tarfile.open(ORACLE_ARCHIVE, "r:gz") as archive:
        oracle = archive.extractfile("one-batch/admitted/oracle.json").read()
    partial = load("partial_preload", oracle)
    admitted = invoke(binary, output / "partial", partial, oracle)
    route = load("route", oracle)
    failed_budget = invoke(binary, output / "route", route, oracle)
    for row, contacts, preloads, passed in ((admitted, 17, 2, True), (failed_budget, 21, 0, False)):
        assert row["assigned"] == row["candidate_source_exact"] == row["schedule_source_exact"] == 12
        assert row["candidate_contacts"] == contacts and row["schedule_contacts"] == 26
        assert row["preparation_attempts"] == 1 and row["verified_preloads"] == preloads
        assert row["paired_source_losses"] == row["candidate_grant_errors"] == row["schedule_grant_errors"] == 0
        assert row["passed"] is passed

    def refused(name, data, reason):
        invoke(binary, output / name, data, oracle, reason)

    foreign = load("foreign_preload", oracle)
    refused("foreign-preload", foreign, "preload signatures do not match the prepared case statement")

    plan, capture, transport = deepcopy(partial)
    alternate = next(row for row in route[1]["cases"] if row["case_id"] == "public-closure-0")
    case = next(row for row in capture["cases"] if row["case_id"] == alternate["case_id"])
    case["schedule_broadcast"]["startup"] = alternate["schedule_broadcast"]["startup"]
    refused("startup-drift", (plan, capture, transport), "policy startup bytes disagree")

    plan, capture, transport = deepcopy(partial)
    case = next(row for row in capture["cases"] if row["case_id"] == "public-closure-0")
    start = json.loads(case["candidate"]["startup"])
    changed_directory = json.loads(start["directory_json"])
    changed_directory["local"]["until"] += 1
    start["directory_json"] = encode(changed_directory).decode()
    for arm in ("candidate", "schedule_broadcast"):
        case[arm]["startup"] = encode(start).decode() + "\n"
    assignment = next(row for row in plan["cases"] if row["case_id"] == case["case_id"])
    assignment["directory_sha256"] = digest(start["directory_json"].encode())
    refused("directory-drift", (plan, capture, transport), "prepared directory differs from the observed case scope")

    plan, capture, transport = deepcopy(partial)
    received = json.loads(capture["preparation_stdout"])
    received["rows"][-1]["prepared"]["checked_routes"] += 1
    capture["preparation_stdout"] = encode(received).decode() + "\n"
    refused("receipt-change", (plan, capture, transport), "captured preparation response disagrees with the batch")

    plan, capture, transport = deepcopy(partial)
    transport["attempts"].clear()
    refused("missing-charge", (plan, capture, transport), "expected one recorded preparation attempt")
    plan, capture, transport = deepcopy(partial)
    transport["attempts"].append(deepcopy(transport["attempts"][0]))
    refused("extra-charge", (plan, capture, transport), "expected one recorded preparation attempt")
    plan, capture, transport = deepcopy(partial)
    transport["attempts"][0]["payer"] = "schedule_broadcast"
    refused("wrong-payer", (plan, capture, transport), "preparation scope, payer or transport charge disagrees")

    plan, capture, transport = deepcopy(partial)
    case = next(row for row in capture["cases"] if row["case_id"] == "public-ordinary-0")
    frame = case["schedule_broadcast"]["frames"][1]
    reply = json.loads(frame["stdin"])
    reply["response"]["receipt"]["until"] += 1
    frame["stdin"] = encode(reply).decode() + "\n"
    refused("changed-reply", (plan, capture, transport), "policy transcripts disagree on reached reply bytes or order")

    plan, capture, transport = deepcopy(partial)
    case = next(row for row in capture["cases"] if row["case_id"] == "public-ordinary-0")
    terminal = case["candidate"]["frames"][-1]
    terminal["stdout"] = terminal["stdout"].replace('"relied_on_proof":false', '"relied_on_proof":true')
    refused("forged-terminal", (plan, capture, transport), "recorded inquiry frames disagree with exact replay")

    summary = {"qualified_partial": admitted, "below_target_route": failed_budget, "refusals": 9}
    (output / "summary.json").write_bytes(encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

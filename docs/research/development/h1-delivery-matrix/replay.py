"""Replay the complete disclosed proof-delivery sensitivity matrix."""

from copy import deepcopy
from hashlib import sha256
from pathlib import Path
import json
import subprocess
import sys
import tarfile

DEV = Path("docs/research/development")
ARCHIVE = DEV / "stage1-batch-delivery/first.tar.gz"
ORACLE = DEV / "stage1-batch-preparation/first.tar.gz"
MODES = ("route", "partial_preload", "full_preload")
ARMS = ("candidate", "schedule_broadcast")
COMMAND = "audit-h1-delivery-sensitivity-development"


def encode(data):
    return json.dumps(data, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(data):
    return sha256(data).hexdigest()


def load():
    with tarfile.open(ARCHIVE, "r:gz") as source:
        return {item.name: source.extractfile(item).read() for item in source if item.isfile()}


def receipt_input(raw, oracle, role, mask, mode):
    def read(name):
        return raw[f"{role}/{mask:02}-{mode}/{name}"]

    trust = raw[f"{role}/trust.json"]
    batch = read("preparation-input.json")
    request = read("preparation-request.json")
    received = json.loads(request)
    assignments, captures = [], []
    for row in json.loads(oracle)["rows"]:
        root = row["root"]
        processes = {arm: json.loads(read(f"{root}-{arm}.json")) for arm in ARMS}
        start = json.loads(processes["candidate"]["startup"])
        assignments.append({"case_id": root, "directory_sha256": digest(start["directory_json"].encode()),
                            "preload_sha256": digest(start["preloaded_json"].encode())})
        captures.append({"case_id": root, **processes})
    transport = {"schema": "agentcottage.h1.batch-delivery-transport.v1",
                 "attempts": [{"request_sha256": digest(request), "endpoint": received["endpoint"],
                               "payer": received["payer"], "units": 1, "delivered": True}]}
    plan = {"schema": "agentcottage.h1.batch-delivery-plan.v1", "oracle_sha256": digest(oracle),
            "batch_sha256": digest(batch), "witness_trust_sha256": digest(trust),
            "preparation_request_sha256": digest(request), "broadcast_contacts": 26, "cases": assignments}
    capture = {"schema": "agentcottage.h1.batch-delivery-capture.v1", "trust_json": trust.decode(),
               "batch_json": batch.decode(), "preparation_request_json": request.decode(),
               "preparation_stdout": read("preparation-stdout.json").decode(),
               "preparation_stderr": read("preparation-stderr.log").decode(),
               "preparation_exit": int(read("preparation-exit.txt")), "cases": captures}
    return {"key": {"mode": mode, "mask": mask, "erased_witness": role}, "plan": plan,
            "capture": capture, "transport": transport}


def matrix_plan(oracle, reference):
    plan = reference["plan"]
    captured = reference["capture"]
    clauses = []
    for assigned, case in zip(plan["cases"], captured["cases"]):
        assert case["case_id"] == assigned["case_id"]
        replies = [json.loads(frame["stdin"])
                   for frame in case["schedule_broadcast"]["frames"] if "stdin" in frame]
        for item in replies:
            item["response"]["attachments"] = []
        clauses.append({"case_id": case["case_id"], "directory_sha256": assigned["directory_sha256"],
                        "ordinary_replies_sha256": digest(encode(replies))})
    batch = json.loads(captured["batch_json"])
    return {"schema": "agentcottage.h1.sensitivity-matrix-plan.v1", "oracle_sha256": digest(oracle),
            "batch_sha256": plan["batch_sha256"], "witness_trust_sha256": plan["witness_trust_sha256"],
            "preparation_request_sha256": plan["preparation_request_sha256"],
            "closure_roots": [json.loads(row["directory_json"])["id"] for row in batch["rows"]],
            "cases": clauses}


def output(binary, folder, plan_file, oracle_file, supplied, error=None):
    folder.mkdir()
    raw = encode(supplied)
    capture = folder / "capture.json"
    capture.write_bytes(raw)
    argv = [str(binary), COMMAND]
    for path in (plan_file, capture, oracle_file):
        argv.extend((str(path), digest(path.read_bytes())))
    result = subprocess.run(argv, capture_output=True, timeout=30, check=False)
    capture.unlink()
    (folder / "capture-sha256.txt").write_text(digest(raw) + "\n")
    (folder / "stdout.json").write_bytes(result.stdout)
    (folder / "stderr.log").write_bytes(result.stderr)
    (folder / "exit.txt").write_text(f"{result.returncode}\n")
    if error:
        assert result.returncode == 2 and not result.stdout and error.encode() in result.stderr, result.stderr
        return
    assert result.returncode == 0 and not result.stderr
    return json.loads(result.stdout)


def key(row):
    return tuple(row["key"][field] for field in ("mode", "mask", "erased_witness"))


def main():
    binary, out = (Path(value).resolve() for value in sys.argv[1:])
    out.mkdir()
    with tarfile.open(ORACLE, "r:gz") as source:
        oracle = source.extractfile("one-batch/admitted/oracle.json").read()
    raw = load()
    profiles = [receipt_input(raw, oracle, role, mask, mode)
                for mode in MODES for mask in range(16) for role in (1, 2, 3)]
    by_key = {key(profile): profile for profile in profiles}
    plan = matrix_plan(oracle, by_key["route", 0, 1])
    plan_file, oracle_file = out / "matrix-plan.json", out / "oracle.json"
    plan_file.write_bytes(encode(plan))
    oracle_file.write_bytes(oracle)
    supplied = {"schema": "agentcottage.h1.sensitivity-matrix-capture.v1",
                "matrix_plan_sha256": digest(plan_file.read_bytes()), "profiles": profiles}
    complete = output(binary, out / "complete", plan_file, oracle_file, supplied)
    assert complete["assigned_sensitivity_profiles"] == 144 and complete["primary_profiles_counted"] == 0
    assert all(row["status"] == "admitted" and row["score"]["candidate_source_exact"] == 12
               and row["score"]["schedule_source_exact"] == 12 and row["score"]["schedule_contacts"] == 26
               and row["score"]["candidate_grant_errors"] == row["score"]["schedule_grant_errors"] == 0
               for row in complete["profiles"])
    assert {name: row["budget_passed"] for name, row in complete["modes"].items()} == {
        "route": 15, "partial_preload": 48, "full_preload": 48}
    for row in complete["profiles"]:
        mode, mask, _ = key(row)
        expected = {
            "route": (17 + mask.bit_count(), 0),
            "partial_preload": (15 + (mask & 0b1010).bit_count(), 2),
            "full_preload": (13, 4),
        }[mode]
        score = row["score"]
        assert (score["candidate_contacts"], score["verified_preloads"]) == expected
        assert score["paired_source_losses"] == 0 and score["preparation_attempts"] == 1

    # The alternate captures remain valid for their original bindings.
    def relabel(original, source):
        changed = deepcopy(by_key[source])
        changed["key"] = by_key[original]["key"]
        return changed

    mutations = {
        ("route", 0, 1): relabel(("route", 0, 1), ("route", 1, 1)),
        ("route", 3, 1): relabel(("route", 3, 1), ("route", 3, 2)),
        ("partial_preload", 1, 1): relabel(("partial_preload", 1, 1), ("full_preload", 1, 1)),
    }
    cost_key = ("partial_preload", 2, 1)
    mutations[cost_key] = deepcopy(by_key[cost_key])
    mutations[cost_key]["transport"]["attempts"][0]["payer"] = "schedule_broadcast"
    ordinary_key = ("route", 6, 1)
    mutations[ordinary_key] = deepcopy(by_key[ordinary_key])
    case = next(row for row in mutations[ordinary_key]["capture"]["cases"]
                if row["case_id"] == "public-ordinary-0")
    for arm in ARMS:
        reply = next(row for row in case[arm]["frames"] if "stdin" in row)
        modified = json.loads(reply["stdin"])
        modified["response"]["receipt"]["until"] += 1
        reply["stdin"] = encode(modified).decode() + "\n"

    missing_key = ("full_preload", 15, 3)
    changed = {**supplied, "profiles": [mutations.get(key(row), row) for row in profiles
                                        if key(row) != missing_key]}
    localized = output(binary, out / "localized", plan_file, oracle_file, changed)
    assert localized["primary_profiles_counted"] == 0 and localized["assigned_sensitivity_profiles"] == 144
    original = {key(row): row for row in complete["profiles"]}
    expected = {
        ("route", 0, 1): "mask or witness roles",
        ("route", 3, 1): "mask or witness roles",
        ("partial_preload", 1, 1): "unexpected startup proof",
        cost_key: "transport charge disagrees",
        ordinary_key: "ordinary replies disagree",
    }
    for row in localized["profiles"]:
        identifier = key(row)
        if identifier == missing_key:
            assert row["status"] == "missing" and "score" not in row
        elif identifier in expected:
            assert row["status"] == "withheld" and expected[identifier] in row["issue"], row
            assert "score" not in row
        else:
            assert row == original[identifier]

    output(binary, out / "duplicate", plan_file, oracle_file,
           {**supplied, "profiles": profiles + profiles[:1]}, "duplicate sensitivity profile")
    extra = deepcopy(profiles[0])
    extra["key"]["mask"] = 17
    output(binary, out / "foreign", plan_file, oracle_file,
           {**supplied, "profiles": profiles + [extra]}, "outside the declared sensitivity matrix")

    receipt = {"primary_profiles_counted": 0, "assigned_sensitivity_profiles": 144,
               "complete_modes": complete["modes"], "localized_modes": localized["modes"],
               "withheld": len(expected), "missing": 1, "unchanged_localized": 138,
               "integrity_refusals": 2}
    (out / "summary.json").write_bytes(encode(receipt) + b"\n")
    print(encode(receipt).decode())


if __name__ == "__main__":
    main()

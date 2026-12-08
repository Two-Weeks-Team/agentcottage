"""Qualify the original reached-only carrier fixture and two synthetic conflicts."""

from copy import deepcopy
import importlib.util
import json
from pathlib import Path
import shlex
import sys
import tarfile


HERE = Path(__file__).resolve().parent
QUALIFICATION = HERE.parent / "h1-relay-condition-qualification"


SOURCE_PIN = "7478b60773ef15a925835b6235cc0b7534f51155c05d970bfd3cd5ec87dc7bc1"
RULES_PIN = "39255798ddb9698e5f3930810003c2764c4e6a8128c9e1593df3bcd9cc0afa41"
BINARY_PIN = "63781e740c661be0f6000fbde36cf8be8f5e50697159ec7f3c85f82375ccde6d"


def local_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


crossed = local_module("crossed_carrier_receipts", HERE.parent / "h1-crossed-carrier-admission/check.py")
sys.path.insert(0, str(QUALIFICATION))
late_carrier = local_module("late_carrier_receipts", QUALIFICATION / "replay.py")
digest = crossed.digest


def legacy_receipt(path):
    with tarfile.open(path, "r:gz") as archive:
        def read(name):
            return archive.extractfile(f"reached/{name}").read()

        _, command, *args = shlex.split(read("command.txt").decode())
        raw = {}
        for location, pin in zip(args[::2], args[1::2], strict=True):
            name = Path(location).name
            raw[name] = read(name)
            assert digest(raw[name]) == pin, name
        return command, raw, (int(read("exit.txt")), read("stdout.json"), read("stderr.log"))


def duplicate_late(binary, fixture, raw, output):
    capture = json.loads(raw["delivery-capture.json"])
    batch = json.loads(raw["delivery-plan.json"])
    original = late_carrier.selected(capture)
    planned = next(row for row in batch["cases"] if row["case_id"] == original["case_id"])
    offers = late_carrier.dispatch_replies(original["schedule_broadcast"])
    assert len(offers) == 3 and not offers[0]["response"]["attachments"] and not offers[2]["response"]["attachments"]
    pair = offers[1]["response"]["attachments"]
    assert [row["witness"] for row in pair] == [2, 3]
    offers[2]["response"]["attachments"] = deepcopy(pair)
    replies = {row["route"]: row["response"] for row in offers}
    driver = late_carrier.load("reached_process_driver", crossed.DEV / "stage1-batch-delivery/replay.py")
    changed = {}
    output.mkdir()
    for arm in ("candidate", "schedule_broadcast"):
        path = output / f"{arm}.json"
        driver.run_arm(binary, arm, path, original[arm]["startup"].encode(), planned["directory_sha256"],
                       batch["witness_trust_sha256"], planned["preload_sha256"], replies)
        changed[arm] = json.loads(path.read_bytes())
    assert changed["candidate"] == original["candidate"]
    assert late_carrier.dispatch_replies(changed["schedule_broadcast"]) == offers
    assert changed["schedule_broadcast"]["frames"][-1] == original["schedule_broadcast"]["frames"][-1]
    original["schedule_broadcast"] = changed["schedule_broadcast"]
    data = {name: json.loads(raw[f"{name}.json"]) for name in fixture.composed.COMMON}
    late_carrier.bind_changed_origin(binary, fixture, output, data, changed["schedule_broadcast"])
    modified = {**raw, "delivery-capture.json": fixture.encode(capture), "source.json": fixture.encode(data["source"])}
    plan = json.loads(raw["joint-plan.json"])
    plan["delivery_capture_sha256"] = digest(modified["delivery-capture.json"])
    effects = json.loads(raw["joint.json"])
    effects.pop("attestations")
    common = {name: modified[f"{name}.json"] for name in fixture.composed.COMMON}
    signed = fixture.seal(plan, effects, fixture.composed.runtime_pins(common))
    modified.update({f"{name}.json": value for name, value in signed.items()})
    return modified


def grade(fixture, receipt, historical, expected_count, issue=None):
    exit_code, stdout, stderr = receipt
    assert exit_code == 1 and stdout and not stderr, (exit_code, stderr)
    actual = json.loads(stdout)
    for field in ("joint", "coverage", "source", "condition"):
        assert actual[field] == historical[field], field
    assert actual["coverage"]["confirmed_attempts"] == 94
    assert actual["joint"]["assigned"] == 48 and actual["joint"]["effect_audit"]["audit_unresolved"] == 1
    assert actual["report"]["primary_disposition"] == "inconclusive"
    wrong, = [row for row in actual["joint"]["effect_audit"]["rows"] if row.get("wrong_day_attributed_independently")]
    assert wrong["attribution"]["independently_attributed_effect"]["day"] == 79
    cell = fixture.composed.completed_cell(actual)
    assert cell["arms"] == fixture.composed.completed_cell(historical)["arms"]
    for arm, charge in (("candidate", 18), ("schedule_broadcast", 26)):
        assert cell["arms"][arm]["charged"] == charge
        assert cell["arms"][arm]["exact"] == 12 and cell["arms"][arm]["incorrect_grants"] == 0
    assert len(cell["compared"]) == expected_count
    assert cell["disposition"] == ("passed" if expected_count else "inconclusive")
    if issue is None:
        assert actual["delivery"]["audit"]["verified_preloads"] == 0
        assert actual["delivery"]["audit"]["preparation_attempts"] == 1
    else:
        assert issue in actual["delivery"]["issue"], actual["delivery"]
    return {"comparisons": expected_count, "disposition": cell["disposition"], "exit": exit_code,
            "observed_physical": 94, "h2_assigned": 48, "candidate_charged": 18, "broadcast_charged": 26,
            "issue": actual["delivery"].get("issue"), "stdout_sha256": digest(stdout)}


def main():
    binary, source_path, rules_path, out = (Path(value).resolve() for value in sys.argv[1:])
    assert digest(binary.read_bytes()) == BINARY_PIN
    assert digest(source_path.read_bytes()) == SOURCE_PIN and digest(rules_path.read_bytes()) == RULES_PIN
    command, original, historical = legacy_receipt(source_path)
    reference = json.loads(historical[1])
    processes = [row["candidate"] for row in json.loads(original["delivery-capture.json"])["cases"]]
    assert all(json.loads(process["startup"])["preloaded_json"] == "[]" for process in processes)
    terminals = [json.loads(process["frames"][-1]["stdout"]) for process in processes]
    assert sum(len(row["attempts"]) for row in terminals) == 17
    assert sum(row["relied_on_proof"] for row in terminals) == 4
    with tarfile.open(rules_path, "r:gz") as archive:
        rules = json.load(archive.extractfile("route/original/matrix/plan.json"))
    condition = {"schema": crossed.CONDITION_SCHEMA, "key": {"mask": 1, "erased_witness": 1, "registry": "complete"},
                 "mode": "route", "rules": rules}
    fixture = crossed.load_fixture()
    out.mkdir()
    old = crossed.invoke(binary, out, "legacy-reached", command, original)
    assert old == historical
    snapshot = duplicate_late(binary, fixture, original, out / "duplicate-child")
    summary = {"scope": "disclosed_synthetic_reached_carrier_controls", "empirical_primary_credit": 0,
               "legacy_historical_bytes_equal": True, "duplicate_candidate_transcript_equal": True, "cases": {}}
    cases = (
        ("reached", crossed.COMMAND, crossed.carrier_inputs(fixture, original, condition), 3, None),
        ("preload-mode-mismatch", crossed.COMMAND,
         crossed.carrier_inputs(fixture, original, {**condition, "mode": "partial_preload"}), 0, "startup proof is missing"),
        ("legacy-duplicate", command, snapshot, 3, None),
        ("duplicate", crossed.COMMAND, crossed.carrier_inputs(fixture, snapshot, condition),
         0, "proof was on a different assigned route"),
    )
    for label, name, inputs, count, issue in cases:
        summary["cases"][label] = grade(fixture, crossed.invoke(binary, out, label, name, inputs), reference, count, issue)
    raw = fixture.encode(summary) + b"\n"
    (out / "summary.json").write_bytes(raw)
    print(raw.decode(), end="")


if __name__ == "__main__":
    main()

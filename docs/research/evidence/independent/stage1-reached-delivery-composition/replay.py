"""Compose an existing no-preload profile and withhold a wrong delivery profile."""

from collections import Counter
import importlib.util
import json
from pathlib import Path
import shlex
import sys
import tarfile


ARMS = ("candidate", "schedule_broadcast")


def reached_delivery(fixture, oracle, folder, first_mask):
    delivery = fixture.delivery_inputs(oracle)
    plan = delivery["delivery-plan"]
    capture = delivery["delivery-capture"]
    totals = Counter()
    with tarfile.open(fixture.DELIVERY, "r:gz") as archive:
        def read(name):
            return archive.extractfile(f"{folder}/{name}").read()

        assert capture["batch_json"].encode() == read("preparation-input.json")
        assert capture["preparation_request_json"].encode() == read("preparation-request.json")
        assert capture["preparation_stdout"].encode() == read("preparation-stdout.json")
        assert capture["preparation_stderr"].encode() == read("preparation-stderr.log")
        assert capture["preparation_exit"] == int(read("preparation-exit.txt"))
        for assignment, case, expected in zip(plan["cases"], capture["cases"], oracle["rows"], strict=True):
            root = expected["root"]
            assert root == assignment["case_id"] == case["case_id"]
            for arm in ARMS:
                process = json.loads(read(f"{root}-{arm}.json"))
                case[arm] = process
                startup = json.loads(process["startup"])
                assert startup["preloaded_json"] == "[]"
                assert fixture.digest(startup["directory_json"].encode()) == assignment["directory_sha256"]
                assignment["preload_sha256"] = fixture.digest(b"[]")
                terminal = json.loads(process["frames"][-1]["stdout"])
                assert terminal["source"] == expected["source"] and terminal["grant"] == expected["grant"]
                assert not terminal["preloaded_checks"]
                replies = [json.loads(frame["stdin"]) for frame in process["frames"] if "stdin" in frame]
                assert [row["route"] for row in replies] == terminal["attempts"]
                totals[arm] += len(replies)
                if root.startswith("public-closure-"):
                    bit = int(root.rsplit("-", 1)[1])
                    first_lost = bool(first_mask & (1 << bit))
                    assert {item["witness"] for item in replies[0]["response"]["attachments"]} == (
                        set() if first_lost else {2, 3}
                    )
                    if first_lost:
                        assert {item["witness"] for item in replies[1]["response"]["attachments"]} == {2, 3}
                    if arm == "candidate":
                        assert terminal["relied_on_proof"] and len(replies) == 1 + first_lost
                        totals["candidate_reached_proofs"] += 1
            assert case["candidate"]["startup"] == case["schedule_broadcast"]["startup"]
    return delivery, totals


def main():
    binary, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    spec = importlib.util.spec_from_file_location("batch_fixture", Path(
        "docs/research/development/stage1-batch-composition/replay.py"))
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    archive = fixture.composed.read_archive(fixture.ARCHIVE, "one-batch/admitted",
                                            (*fixture.composed.COMMON, "inventory"))
    inventory = archive.pop("inventory")
    data = {key: json.loads(value) for key, value in archive.items()}
    intended, totals = reached_delivery(fixture, data["oracle"], "1/01-route", 1)
    wrong_profile, other = reached_delivery(fixture, data["oracle"], "1/03-route", 3)
    assert totals == {"candidate": 17, "schedule_broadcast": 26, "candidate_reached_proofs": 4}
    assert other == {"candidate": 18, "schedule_broadcast": 26, "candidate_reached_proofs": 4}
    fixture.join_origin(data, intended)
    common = {key: fixture.encode(value) for key, value in data.items()}
    conditioned = fixture.composed.joined_plan(common, fixture.prior.planned_joint(data), fixture.digest(inventory))
    effects_path = output / "effects"
    effects_path.mkdir()
    plan, effects, runtime, _ = fixture.fixture.fixture(data, effects_path)
    assert plan == conditioned["joint"] and runtime == fixture.composed.runtime_pins(common)
    assert len(data["cost"]["launches"]) == 94
    assert sum(row["units"] for row in data["cost"]["meter"]) == 94

    def invoke(label, delivery):
        extras = {name: fixture.encode(value) for name, value in delivery.items()}
        plan = {"schema": "agentcottage.h1h2.crossed-batch-delivery-plan.v1", "conditioned": conditioned,
                **{key.replace("-", "_") + "_sha256": fixture.digest(raw) for key, raw in extras.items()}}
        inputs = {**common, "inventory": inventory, **fixture.seal(plan, effects, runtime), **extras}
        root = output / label
        receipt = fixture.composed.invoke(binary, root, fixture.COMMAND, inputs)
        pins = {name: fixture.digest(value) for name, value in inputs.items()}
        argv = [str(binary), fixture.COMMAND]
        for name, digest in pins.items():
            argv.extend((str(root / f"{name}.json"), digest))
        (root / "command.txt").write_text(shlex.join(argv) + "\n")
        report = fixture.composed.report(receipt)
        assert report["coverage"]["confirmed_attempts"] == report["coverage"]["matched_attempts"] == 94
        assert not report["coverage"]["issues"]
        assert report["report"]["primary_disposition"] == "inconclusive"
        return report, {"exit": receipt.returncode, "stdout_sha256": fixture.digest(receipt.stdout), "pins": pins}

    valid, valid_receipt = invoke("reached", intended)
    control, control_receipt = invoke("wrong-delivery-profile", wrong_profile)
    admissible = fixture.composed.completed_cell(valid)
    withheld = fixture.composed.completed_cell(control)
    assert valid["delivery"]["audit"]["verified_preloads"] == 0
    assert valid["delivery"]["audit"]["preparation_attempts"] == 1
    assert valid["delivery"]["audit"]["candidate_contacts"] == 18
    assert valid["delivery"]["audit"]["schedule_contacts"] == 26
    assert admissible["primary"] and admissible["disposition"] == "passed" and len(admissible["compared"]) == 3
    assert valid["report"]["primary_inconclusive"] == 98
    for arm, cost in zip(ARMS, (18, 26), strict=True):
        assert admissible["arms"][arm]["charged"] == cost and admissible["arms"][arm]["exact"] == 12
    assert "terminal or reply differs" in control["delivery"]["issue"]
    assert withheld["disposition"] == "inconclusive" and not withheld["compared"]
    assert control["report"]["primary_inconclusive"] == 99
    assert withheld["arms"] == admissible["arms"] and control["joint"] == valid["joint"]
    audit = valid["joint"]["effect_audit"]
    assert len(audit["rows"]) == audit["assigned"] == 48 and audit["audit_unresolved"] == 1
    wrong_day, = (row for row in audit["rows"] if row.get("wrong_day_attributed_independently"))
    observed, = (row for row in effects["records"]["rows"] if row["authority"]["scope"] == wrong_day["scope"])
    assert observed["inquiry"]["source"]["day"] == 80 and observed["execution"]["claim"]["day"] == 80
    assert json.loads(observed["audit_readback"]["reading"]["bytes"])["day"] == 79
    assert wrong_day["attribution"]["independently_attributed_effect"]["day"] == 79
    assert wrong_day["independent"]["confirmation"] is None
    for name in (*common, "inventory", "delivery-transport"):
        assert valid_receipt["pins"][name] == control_receipt["pins"][name]

    result = {"scope": "disclosed_local_synthetic_reached_delivery", "inquiry_attempts": dict(totals),
              "verified_preloads": 0, "charged_preparations": 1, "candidate_charged": 18, "broadcast_charged": 26,
              "both_source_exact": 12, "physical_attempts": 94, "primary_inconclusive_cells": 98,
              "h2_assigned": 48, "h2_audit_unresolved": 1, "independently_attributed_day": 79, "reached": valid_receipt,
              "wrong_profile": {**control_receipt, "issue": control["delivery"]["issue"], "comparisons": 0,
                                "same_h2": True, "same_charged_attempts": True}}
    (output / "first.json").write_bytes(fixture.encode(result) + b"\n")
    print(json.dumps({key: value for key, value in result.items() if key not in ("reached", "wrong_profile")}))


if __name__ == "__main__":
    main()

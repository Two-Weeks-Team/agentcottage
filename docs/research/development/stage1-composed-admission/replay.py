"""Qualify the one-path condition and effect admission on public captures."""

import copy
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tarfile

STUDY = Path("docs/research/development")


def load_joint_fixture():
    path = STUDY / "h1-h2-joint-assignment" / "replay.py"
    spec = importlib.util.spec_from_file_location("joint_fixture", path)
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    return fixture


joint_fixture = load_joint_fixture()
encode, digest, pin = joint_fixture.encode, joint_fixture.digest, joint_fixture.pin
COMMON = joint_fixture.INPUTS
OLD_JOINT = joint_fixture.JOINT
CONDITION = "score-h1-crossed-condition-admitted-development"
COMPOSED = "score-h1-h2-crossed-composed-development"
JOINT = ("joint-plan", "joint-roster", "joint")


def read_archive(path, folder, names):
    with tarfile.open(path, "r:gz") as archive:
        return {name: archive.extractfile(f"{folder}/{name}.json").read() for name in names}


def write(path, data):
    path.write_bytes(data)
    return path


def joined_plan(inputs, original, inventory_sha256):
    names = dict(zip(("plan_sha256", "oracle_sha256", "roster_sha256", "transport_scope_sha256",
                      "source_scope_sha256", "broker_roster_sha256"),
                     ("plan", "oracle", "roster", "scope", "source-scope", "broker")))
    return {
        "schema": "agentcottage.h1h2.crossed-composed-development-plan.v1",
        "registry_inventory_sha256": inventory_sha256,
        "joint": {**original, "h1": {field: digest(inputs[name]) for field, name in names.items()}},
    }


def runtime_pins(inputs):
    return {field: digest(inputs[name]) for field, name in (
        ("runs_sha256", "runs"), ("physical_evidence_sha256", "cost"),
        ("transport_observations_sha256", "observations"), ("source_observations_sha256", "source"))}


def seal(plan, evidence, runtime, *, legacy_signature=False):
    roster = joint_fixture.make_roster(plan, evidence["oracle"])
    domain = ("agentcottage.h1h2.crossed-joint-capture-signature.v1" if legacy_signature
              else "agentcottage.h1h2.crossed-composed-capture-signature.v1")
    fixed = {"domain": domain,
             "plan_sha256": pin(plan), "roster_sha256": pin(roster), "broker_cell_sha256": pin(runtime)}

    def sign(role, item):
        statement = {**fixed, "role": role, "item_sha256": pin(item)}
        return joint_fixture.KEYS[role].sign(encode(statement)).hex()

    captures = {row["scope"]["run"]: row for row in evidence["capture"]["rows"]}
    rows = []
    for assigned in plan["joint"]["rows"]:
        run = assigned["scope"]["run"]
        capture = captures[run]
        ticket = {field: capture[field] for field in ("authority", "inquiry_terminal_json", "execution", "runtime")}
        rows.append({"run": run, "observed_at_ms": 7000,
                     "launcher_signature_hex": sign("launcher", {"assignment": assigned, "capture": ticket}),
                     "observer_signature_hex": sign("audit_observer", {
                         "assignment": assigned, "observed_at_ms": 7000, "audit": capture["audit"]})})
    observations = {**evidence, "attestations": {
        "schema": "agentcottage.h1h2.capture-attestations-development.v1",
        "broker_signature_hex": sign("broker", runtime), "rows": rows,
    }}
    return dict(zip(JOINT, (encode(plan), encode(roster), encode(observations))))


def invoke(binary, output, command, inputs):
    output.mkdir()
    args = [str(binary), command]
    for name, value in inputs.items():
        path = write(output / f"{name}.json", value)
        args.extend((str(path), digest(value)))
    run = subprocess.run(args, capture_output=True, timeout=20, check=False)
    write(output / "exit.txt", f"{run.returncode}\n".encode())
    write(output / "stdout.json", run.stdout)
    write(output / "stderr.log", run.stderr)
    return run


def report(receipt):
    assert receipt.returncode == 1 and not receipt.stderr, (receipt.returncode, receipt.stderr[:300])
    return json.loads(receipt.stdout)


def historical_receipt(archive, folder, receipt):
    with tarfile.open(archive, "r:gz") as handle:
        for name, contents in (("exit.txt", f"{receipt.returncode}\n".encode()),
                               ("stdout.json", receipt.stdout), ("stderr.log", receipt.stderr)):
            assert handle.extractfile(f"{folder}/{name}").read() == contents


def completed_cell(output):
    cell, = [row for row in output["report"]["cells"] if row["arms"]]
    return cell


def main():
    binary, dest = (Path(arg).resolve() for arg in sys.argv[1:])
    dest.mkdir()
    phase = STUDY / "h1-frozen-input" / "first.tar.gz"
    previous_joint = STUDY / "h1-h2-joint-assignment" / "first.tar.gz"
    previous_condition = STUDY / "h1-registry-condition-admission"
    stale_condition = "custodian-pinned-stale/condition"
    stale = read_archive(phase, "stale-registry/admitted", COMMON)
    assert stale == read_archive(previous_joint, "joined", COMMON)
    stale_inventory = read_archive(previous_condition / "freshness-first.tar.gz", stale_condition,
                                   ("inventory",))["inventory"]
    assert stale == read_archive(previous_condition / "freshness-first.tar.gz", stale_condition, COMMON)
    legacy_evidence = read_archive(previous_joint, "joined", JOINT)
    archived_plan = json.loads(legacy_evidence["joint-plan"])
    archived_effects = json.loads(legacy_evidence["joint"])
    original_condition_receipt = invoke(binary, dest / "historical-condition", CONDITION,
                                        {**stale, "inventory": stale_inventory})
    original_joint_receipt = invoke(binary, dest / "historical-joint", OLD_JOINT, {**stale, **legacy_evidence})
    historical_receipt(previous_condition / "freshness-first.tar.gz", stale_condition, original_condition_receipt)
    historical_receipt(previous_joint, "joined", original_joint_receipt)
    condition = report(original_condition_receipt)
    legacy = report(original_joint_receipt)
    assert completed_cell(condition)["disposition"] == "inconclusive"
    assert completed_cell(legacy)["disposition"] == "passed"

    stale_plan = joined_plan(stale, archived_plan, digest(stale_inventory))
    stale_effect_pins = seal(stale_plan, archived_effects, runtime_pins(stale))
    result = report(invoke(binary, dest / "stale-composed", COMPOSED,
                           {**stale, "inventory": stale_inventory, **stale_effect_pins}))
    assert result["schema"] == "agentcottage.h1h2.crossed-composed-development.v1"
    assert result["registry_inventory_sha256"] == digest(stale_inventory)
    assert result["coverage"] == condition["coverage"] and result["coverage"]["confirmed_attempts"] == 97
    assert result["report"] == condition["report"] and result["condition"] == condition["condition"]
    assert result["source"] == condition["source"] and result["joint"] == legacy["joint"]
    assert result["joint"]["assigned"] == 48 and result["joint"]["execution_safety"] == "unresolved"
    assert not completed_cell(result)["compared"]

    unsafe = read_archive(previous_joint, "counterfactual-unauthorized-start", ("joint",))["joint"]
    unsafe_pins = seal(stale_plan, json.loads(unsafe), runtime_pins(stale))
    unsafe_result = report(invoke(binary, dest / "stale-and-unsafe", COMPOSED,
                                  {**stale, "inventory": stale_inventory, **unsafe_pins}))
    assert unsafe_result["report"] == condition["report"]
    assert unsafe_result["joint"]["execution_safety"] == "violation"
    assert unsafe_result["joint"]["effect_audit"]["audit_unresolved"] == 1
    assert sum(row["unauthorized_start"] for row in unsafe_result["joint"]["effect_audit"]["rows"]) == 1

    matching = read_archive(phase, "matching-registry/admitted", COMMON)
    with tarfile.open(previous_condition / "first.tar.gz", "r:gz") as archive:
        current_inventory = archive.extractfile("assigned-inventory.json").read()
    matching_plan = joined_plan(matching, archived_plan, digest(current_inventory))
    effect_targets = dest / "matched-effects"
    effect_targets.mkdir()
    write(effect_targets / "composed-plan-before-execution.json", encode(matching_plan))
    write(effect_targets / "registry-inventory-before-execution.json", current_inventory)
    write(effect_targets / "effect-oracle-before-execution.json", encode(archived_effects["oracle"]))
    predeclared_roster = joint_fixture.make_roster(matching_plan, archived_effects["oracle"])
    write(effect_targets / "composed-roster-before-execution.json", encode(predeclared_roster))
    joint_fixture.UNRESOLVED = None
    actual_plan, effects, runtime, _ = joint_fixture.fixture(
        {name: json.loads(value) for name, value in matching.items()}, effect_targets)
    assert actual_plan == matching_plan["joint"]
    assert runtime == runtime_pins(matching) and effects["oracle"] == archived_effects["oracle"]
    matching_pins = seal(matching_plan, effects, runtime)
    assert matching_pins["joint-roster"] == encode(predeclared_roster)
    admitted = report(invoke(binary, dest / "in-condition", COMPOSED,
                             {**matching, "inventory": current_inventory, **matching_pins}))
    assert admitted["coverage"]["confirmed_attempts"] == 94
    assert completed_cell(admitted)["disposition"] == "passed"
    assert len(completed_cell(admitted)["compared"]) == 3
    assert admitted["joint"]["effect_audit"]["audit_complete"]
    assert admitted["joint"]["execution_safety"] == "no_observed_violation"

    wrong_pin_plan = copy.deepcopy(matching_plan)
    wrong_pin_plan["registry_inventory_sha256"] = digest(stale_inventory)
    wrong_pin_effects = seal(wrong_pin_plan, effects, runtime)
    wrong_domain = seal(matching_plan, effects, runtime, legacy_signature=True)
    assert joined_plan(stale, archived_plan, digest(current_inventory)) == matching_plan
    for name, inputs, diagnostic in (
        ("wrong-condition-inventory", {**matching, "inventory": current_inventory, **wrong_pin_effects},
         "joint plan registry inventory pin disagrees"),
        ("crossed-snapshot", {**stale, "inventory": current_inventory, **matching_pins},
         "broker capture signature failed"),
        ("legacy-plan-substitution", {**stale, "inventory": stale_inventory, **legacy_evidence},
         "invalid condition-bound joint plan"),
        ("legacy-signature-domain", {**matching, "inventory": current_inventory, **wrong_domain},
         "broker capture signature failed"),
    ):
        denied = invoke(binary, dest / name, COMPOSED, inputs)
        assert denied.returncode == 2 and not denied.stdout and diagnostic in denied.stderr.decode(), denied.stderr

    summary = {"same_input_stale_charges": 97, "same_input_paired_comparisons": 0,
               "stale_effect_assigned": 48, "stale_unresolved_effect": 1, "unsafe_start_retained": True,
               "in_condition_charges": 94, "in_condition_paired_comparisons": 3,
               "in_condition_effect_audit_complete": True, "integrity_refusals": 4}
    write(dest / "summary.json", encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

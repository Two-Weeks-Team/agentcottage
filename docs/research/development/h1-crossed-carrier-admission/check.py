"""Exercise the new Rust scorer on the retained third-carrier regression."""

from copy import deepcopy
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tarfile


DEV = Path("docs/research/development")
COMMAND = "score-h1-h2-crossed-carrier-development"
JOINT_DOMAIN = "agentcottage.h1h2.crossed-carrier-capture-signature.v1"
CUSTODY_DOMAIN = "agentcottage.h1.carrier-condition-custody-signature.v1"
PLAN_SCHEMA = "agentcottage.h1h2.crossed-carrier-development-plan.v1"
CONDITION_SCHEMA = "agentcottage.h1.carrier-condition-development.v1"
ARCHIVE_PIN = "39255798ddb9698e5f3930810003c2764c4e6a8128c9e1593df3bcd9cc0afa41"
LABELS = ("original", "original-origin", "matched-origin")


def digest(raw):
    return sha256(raw).hexdigest()


def load_fixture():
    spec = importlib.util.spec_from_file_location("archived_composition", DEV / "stage1-batch-composition/replay.py")
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    return fixture


def load_invocation(archive, prefix):
    def read(name):
        return archive.extractfile(f"{prefix}/{name}").read()

    old = json.loads(read("invocation.json"))
    command, *argv = old["argv"][1:]
    inputs = {}
    for name, pin in zip(argv[::2], argv[1::2], strict=True):
        inputs[name] = read(name)
        assert digest(inputs[name]) == pin, name
    return command, inputs, (old["exit"], read("stdout.json"), read("stderr.log"))


def invoke(binary, root, label, command, inputs):
    directory = root / label
    directory.mkdir()
    argv = [str(binary), command]
    literal = ["$BINARY", command]
    for name, data in inputs.items():
        path = directory / name
        path.write_bytes(data)
        argv.extend((str(path), digest(data)))
        literal.extend((name, digest(data)))
    run = subprocess.run(argv, capture_output=True, timeout=20, check=False)
    (directory / "stdout.json").write_bytes(run.stdout)
    (directory / "stderr.log").write_bytes(run.stderr)
    (directory / "invocation.json").write_text(json.dumps({"argv": literal, "exit": run.returncode}) + "\n")
    return run.returncode, run.stdout, run.stderr


def custody(fixture, inputs, body):
    keys = fixture.fixtures.transport.fixture.KEYS
    return fixture.fixtures.sign(keys["custodian"], "custodian", body, CUSTODY_DOMAIN,
                                 digest(inputs["plan.json"]), digest(inputs["roster.json"]), digest(inputs["broker.json"]))


def effect_seal(fixture, plan, evidence, runtime):
    # The production fixture builder still emits the legacy domain. Re-sign its
    # same role projections for the versioned command without changing evidence.
    sealed = fixture.seal(plan, evidence, runtime)
    signed = json.loads(sealed["joint"])
    context = {"domain": JOINT_DOMAIN, "plan_sha256": digest(sealed["joint-plan"]),
               "roster_sha256": digest(sealed["joint-roster"]), "broker_cell_sha256": fixture.pin(runtime)}

    def signature(role, payload):
        statement = fixture.encode({**context, "role": role, "item_sha256": fixture.pin(payload)})
        return fixture.fixture.KEYS[role].sign(statement).hex()

    attestations = signed["attestations"]
    attestations["broker_signature_hex"] = signature("broker", runtime)
    captured = {row["scope"]["run"]: row for row in evidence["capture"]["rows"]}
    for row, assignment in zip(attestations["rows"], plan["conditioned"]["joint"]["rows"], strict=True):
        assert row["run"] == assignment["scope"]["run"]
        actual = captured[row["run"]]
        ticket = {name: actual[name] for name in ("authority", "inquiry_terminal_json", "execution", "runtime")}
        row["launcher_signature_hex"] = signature("launcher", {"assignment": assignment, "capture": ticket})
        row["observer_signature_hex"] = signature("audit_observer", {
            "assignment": assignment, "observed_at_ms": row["observed_at_ms"], "audit": actual["audit"],
        })
    return {**sealed, "joint": fixture.encode(signed)}


def carrier_inputs(fixture, inputs, body, *, bad_signature=False):
    plan = json.loads(inputs["joint-plan.json"])
    plan["schema"] = PLAN_SCHEMA
    signed = custody(fixture, inputs, body)
    if bad_signature:
        signed = "00" * 64
    plan["carrier"] = {"condition": body, "signature": signed}
    effects = json.loads(inputs["joint.json"])
    effects.pop("attestations")
    common = {name: inputs[f"{name}.json"] for name in fixture.composed.COMMON}
    sealed = effect_seal(fixture, plan, effects, fixture.composed.runtime_pins(common))
    return {**inputs, **{f"{name}.json": data for name, data in sealed.items()}}


def checked_result(fixture, name, result, original):
    exit_code, stdout, stderr = result
    assert exit_code == 1 and stdout and not stderr, (name, exit_code, stderr.decode())
    observed = json.loads(stdout)
    assert observed["scope"] == "synthetic_shared_carrier_delivery_and_effect_capture"
    assert observed["report"]["primary_disposition"] == "inconclusive"
    assert observed["coverage"] == original["coverage"] and observed["coverage"]["confirmed_attempts"] == 91
    assert observed["source"] == original["source"] and observed["condition"] == original["condition"]
    assert observed["joint"] == original["joint"]
    assert observed["joint"]["assigned"] == 48 and observed["joint"]["effect_audit"]["audit_unresolved"] == 1
    cell = fixture.composed.completed_cell(observed)
    assert cell["arms"] == fixture.composed.completed_cell(original)["arms"]
    assert cell["arms"]["candidate"]["charged"] == 15
    assert cell["arms"]["schedule_broadcast"]["charged"] == 26
    assert all(arm["exact"] == 12 for arm in cell["arms"].values())
    if name == "original":
        assert cell["disposition"] == "passed" and len(cell["compared"]) == 3
        assert observed["delivery"] == original["delivery"]
    else:
        assert cell["disposition"] == "inconclusive" and not cell["compared"]
        issue = "terminal or reply differs" if name == "original-origin" else "carrier proof disagrees"
        assert issue in observed["delivery"]["issue"], observed["delivery"]
    return {"exit": exit_code, "comparisons": len(cell["compared"]), "disposition": cell["disposition"],
            "physical_attempts": observed["coverage"]["confirmed_attempts"], "h2_assignments": observed["joint"]["assigned"],
            "delivery_issue": observed["delivery"].get("issue"), "stdout_sha256": digest(stdout)}


def main():
    binary, archive_path, output = (Path(value).resolve() for value in sys.argv[1:])
    assert digest(archive_path.read_bytes()) == ARCHIVE_PIN
    fixture = load_fixture()
    output.mkdir()
    with tarfile.open(archive_path, "r:gz") as archive:
        matrix_command, matrix_inputs, old = load_invocation(archive, "partial_preload/original/matrix")
        rules = json.loads(matrix_inputs["plan.json"])
        records = {label: load_invocation(archive, f"partial_preload/composed-{label}") for label in LABELS}
        for label, (command, inputs, previous) in records.items():
            assert invoke(binary, output, f"legacy-{label}", command, inputs) == previous
        for mode in ("partial_preload", "route"):
            for case in ("original", "late"):
                command, data, previous = load_invocation(archive, f"{mode}/{case}/matrix")
                assert command == matrix_command
                assert invoke(binary, output, f"matrix-{mode}-{case}", command, data) == previous

    body = {"schema": CONDITION_SCHEMA, "key": {"mask": 1, "erased_witness": 1, "registry": "complete"},
            "mode": "partial_preload", "rules": rules}
    summary = {"scope": "development_only", "empirical_primary_credit": 0, "legacy_unchanged": 3,
               "standalone_matrix_unchanged": 4, "profiles": {}, "refusals": {}}
    _, _, original = records["original"]
    for label, (_, inputs, _) in records.items():
        report = invoke(binary, output, label, COMMAND, carrier_inputs(fixture, inputs, body))
        summary["profiles"][label] = checked_result(fixture, label, report, json.loads(original[1]))

    _, inputs, _ = records["original"]
    wrong_key = deepcopy(body)
    wrong_key["key"]["mask"] = 0
    swapped = deepcopy(body)
    swapped["rules"]["closure_roots"][0], swapped["rules"]["closure_roots"][1] = (
        swapped["rules"]["closure_roots"][1], swapped["rules"]["closure_roots"][0]
    )
    for label, supplied, reason in (
        ("legacy-plan", inputs, "joint plan delivery pins disagree"),
        ("wrong-key", carrier_inputs(fixture, inputs, wrong_key), "carrier condition scope"),
        ("changed-order", carrier_inputs(fixture, inputs, swapped), "carrier condition scope"),
        ("bad-custody", carrier_inputs(fixture, inputs, body, bad_signature=True), "carrier condition scope"),
    ):
        exit_code, stdout, stderr = invoke(binary, output, label, COMMAND, supplied)
        assert exit_code == 2 and not stdout and reason.encode() in stderr, (label, exit_code, stdout, stderr)
        summary["refusals"][label] = {"exit": exit_code, "message": stderr.decode().strip()}
    (output / "summary.json").write_bytes(fixture.encode(summary) + b"\n")
    print(json.dumps(summary, sort_keys=True))


if __name__ == "__main__":
    main()

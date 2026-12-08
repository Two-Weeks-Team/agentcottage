"""Replay the same disclosed response placement through three actual Rust CLIs."""

from copy import deepcopy
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tarfile


HERE = Path(__file__).resolve().parent
DEV = Path("docs/research/development")
PINS = json.loads((HERE / "pins.json").read_bytes())
ORACLE = json.loads((HERE / "oracle.json").read_bytes())
ROOT = ORACLE["root"]
ARMS = ("candidate", "schedule_broadcast")
MODES = ("partial_preload", "route")


def digest(raw):
    return sha256(raw).hexdigest()


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def capture_receipt(binary, command, folder, inputs, stdin=None):
    folder.mkdir()
    argv = ["$BINARY", command]
    resolved = [str(binary), command]
    for name, raw in inputs.items():
        path = folder / f"{name}.json"
        path.write_bytes(raw)
        argv.extend((path.name, digest(raw)))
        resolved.extend((str(path), digest(raw)))
    if stdin is not None:
        (folder / "stdin.json").write_bytes(stdin)
    receipt = subprocess.run(resolved, input=stdin, capture_output=True, timeout=20, check=False)
    (folder / "invocation.json").write_text(json.dumps({"argv": argv, "exit": receipt.returncode}) + "\n")
    (folder / "stdout.json").write_bytes(receipt.stdout)
    (folder / "stderr.log").write_bytes(receipt.stderr)
    assert not receipt.stderr, receipt.stderr
    return receipt.returncode, json.loads(receipt.stdout)


def selected(capture):
    return next(case for case in capture["cases"] if case["case_id"] == ROOT)


def dispatch_replies(process):
    return [json.loads(frame["stdin"]) for frame in process["frames"] if "stdin" in frame]


def move_pair(binary, driver, folder, profile):
    changed = deepcopy(profile)
    case = selected(changed["capture"])
    assigned = next(row for row in changed["plan"]["cases"] if row["case_id"] == ROOT)
    old = dispatch_replies(case["schedule_broadcast"])
    assert len(old) == ORACLE["width"] and all(row["response"]["status"] == "delivered" for row in old)
    previous = ORACLE["required_carrier_ordinal"] - 1
    target = ORACLE["alternate_carrier_ordinal"] - 1
    variants = deepcopy(old)
    pair = variants[previous]["response"]["attachments"]
    assert [item["witness"] for item in pair] == ORACLE["witness_roles"]
    assert all(not row["response"]["attachments"] for count, row in enumerate(old) if count != previous)
    variants[previous]["response"]["attachments"] = []
    variants[target]["response"]["attachments"] = pair
    offers = {row["route"]: row["response"] for row in variants}
    folder.mkdir()
    for arm in ARMS:
        old_process = case[arm]
        path = folder / f"{arm}.json"
        terminal = driver.run_arm(binary, arm, path, old_process["startup"].encode(),
                                  assigned["directory_sha256"], changed["plan"]["witness_trust_sha256"],
                                  assigned["preload_sha256"], offers)
        case[arm] = json.loads(path.read_bytes())
        assert case[arm]["startup"] == old_process["startup"]
        assert terminal["source"] == {"day": ORACLE["candidate_target_day"], "disposition": "select"}
        assert terminal["grant"] == json.loads(old_process["frames"][-1]["stdout"])["grant"]
    assert dispatch_replies(case["schedule_broadcast"]) == variants
    return changed


def case_check(binary, matrix, folder, oracle, reference, original, changed):
    plan = matrix.matrix_plan(oracle, reference)
    assert plan["closure_roots"][0] == ROOT
    results = {}
    for tag, profile in (("original", original), ("late", changed)):
        case_folder = folder / tag
        case_folder.mkdir()
        capture = profile["capture"]
        exit_code, batch = capture_receipt(binary, "audit-h1-batch-delivery-development", case_folder / "batch", {
            "plan": matrix.encode(profile["plan"]), "capture": matrix.encode(capture),
            "transport": matrix.encode(profile["transport"]), "oracle": oracle,
        })
        assert exit_code == 0
        assert batch["schedule_contacts"] == ORACLE["schedule_contacts"]
        assert batch["preparation_attempts"] == ORACLE["preparation"]
        assert batch["candidate_source_exact"] == batch["schedule_source_exact"] == ORACLE["exact_per_arm"]
        assert batch["candidate_grant_errors"] == batch["schedule_grant_errors"] == ORACLE["grant_errors"]
        mode = profile["key"]["mode"]
        when = "before" if tag == "original" else "after"
        target_contacts = len(dispatch_replies(selected(capture)["candidate"]))
        assert batch["candidate_contacts"] == ORACLE[mode][when]
        assert target_contacts == ORACLE[mode][f"target_candidate_attempts_{when}"]
        assert batch["passed"] == (batch["candidate_contacts"] <= ORACLE["cap"])

        raw_plan = matrix.encode(plan)
        supplied = {"schema": "agentcottage.h1.sensitivity-matrix-capture.v1",
                    "matrix_plan_sha256": digest(raw_plan), "profiles": [profile]}
        matrix_exit, scored = capture_receipt(binary, matrix.COMMAND, case_folder / "matrix", {
            "plan": raw_plan, "capture": matrix.encode(supplied), "oracle": oracle,
        })
        assert matrix_exit == 0 and scored["primary_profiles_counted"] == 0
        assert scored["assigned_sensitivity_profiles"] == 144
        row, = [item for item in scored["profiles"] if item["key"] == profile["key"]]
        assert row["status"] == ("admitted" if tag == "original" else "withheld")
        if tag == "late":
            assert "score" not in row and "carrier proof disagrees with the assigned mask" in row["issue"]
        assert sum(item["status"] == "missing" for item in scored["profiles"]) == 143
        results[tag] = {"batch": batch, "matrix": row, "target_candidate_attempts": target_contacts,
                        "batch_exit": exit_code, "matrix_exit": matrix_exit}
    return results


def bind_changed_origin(binary, fixture, folder, data, replacement):
    matches = [row for row in data["source"]["processes"]
               if row["run"].endswith(f".schedule_broadcast.{ROOT}")]
    process, = matches
    requests = {digest(row["request_json"].encode()): row["request_json"].encode()
                for row in data["cost"]["launches"]}
    new_replies = dispatch_replies(replacement)
    for read, reply in zip(process["reads"], new_replies, strict=True):
        consumed = json.loads(read["consumed_json"])
        if consumed["route_reply"] == reply["response"]:
            continue
        envelope = json.loads(read["envelope_json"])
        frame = json.loads(envelope["frame_json"])
        assert frame["endpoint"] == reply["route"] and frame["sequence"] == reply["sequence"]
        assert frame["reply"]["status"] == "delivered_route"
        assert frame["reply"]["receipt"] == reply["response"]["receipt"]
        frame["reply"]["attachments"] = reply["response"]["attachments"]
        raw_reply = fixture.encode(frame) + b"\n"
        statement = json.dumps({"domain": "agentcottage.broker-reply-signature.v1",
                                "request_sha256": read["request_sha256"],
                                "roster_sha256": fixture.pin(data["broker"]),
                                "reply_sha256": digest(raw_reply)}, separators=(",", ":")).encode()
        key = fixture.fixtures.source.key(frame["reply"]["origin_ref"])
        envelope["frame_json"] = raw_reply.decode()
        envelope["signature_hex"] = key.sign(statement).hex()
        read["envelope_json"] = (fixture.encode(envelope) + b"\n").decode()
        consumed["route_reply"]["attachments"] = reply["response"]["attachments"]
        normalized = folder / f"normalize-{reply['sequence']}"
        exit_code, replayed = capture_receipt(binary, "validate-signed-broker-response-development", normalized, {
            "request": requests[read["request_sha256"]], "roster": fixture.encode(data["broker"]),
        }, stdin=read["envelope_json"].encode())
        assert exit_code == 0 and replayed == consumed
        read["consumed_json"] = (normalized / "stdout.json").read_text()
    assert process["terminal_json"] == replacement["frames"][-1]["stdout"]
    fixture.fixtures.sign_process(data)


def composed_check(binary, fixture, folder, original, changed):
    composed = fixture.composed
    archive = DEV / "stage1-batch-composition/first.tar.gz"
    delivery_keys = ("delivery-plan", "delivery-capture", "delivery-transport")
    raw = composed.read_archive(archive, "admitted", (*composed.COMMON, "inventory", *composed.JOINT, *delivery_keys))
    old = {name: json.loads(value) for name, value in raw.items()}
    assert old["delivery-capture"] == original["capture"]
    assert old["delivery-plan"] == original["plan"] and old["delivery-transport"] == original["transport"]
    with tarfile.open(archive, "r:gz") as handle:
        original_bytes = handle.extractfile("admitted/stdout.json").read()
    before_exit, baseline = capture_receipt(binary, fixture.COMMAND, folder / "composed-original", raw)
    assert before_exit == 1
    assert (folder / "composed-original/stdout.json").read_bytes() == original_bytes
    assert composed.completed_cell(baseline)["key"] == ORACLE["key"]
    candidate_before = selected(original["capture"])["candidate"]
    assert candidate_before == selected(changed["capture"])["candidate"]
    altered = deepcopy(old)
    bind_changed_origin(binary, fixture, folder, altered, selected(changed["capture"])["schedule_broadcast"])
    assert altered["source"] != old["source"]
    effects = {name: value for name, value in old["joint"].items() if name != "attestations"}
    raw_delivery = fixture.encode(changed["capture"])
    plan = {**old["joint-plan"], "delivery_capture_sha256": digest(raw_delivery)}

    results = {"original": summarize_composed(composed, baseline, before_exit)}
    for tag, source in (("original-origin", raw["source"]), ("matched-origin", fixture.encode(altered["source"]))):
        inputs = {name: raw[name] for name in composed.COMMON}
        inputs["source"] = source
        signed = fixture.seal(plan, effects, composed.runtime_pins(inputs))
        inputs.update(inventory=raw["inventory"], **signed)
        inputs.update({name: raw[name] for name in delivery_keys})
        inputs["delivery-capture"] = raw_delivery
        exit_code, report = capture_receipt(binary, fixture.COMMAND, folder / f"composed-{tag}", inputs)
        assert exit_code == 1
        assert report["coverage"] == baseline["coverage"] and report["source"] == baseline["source"]
        assert report["joint"] == baseline["joint"] and report["condition"] == baseline["condition"]
        assert composed.completed_cell(report)["arms"] == composed.completed_cell(baseline)["arms"]
        results[tag] = summarize_composed(composed, report, exit_code)
    assert "terminal or reply differs" in results["original-origin"]["delivery"]["issue"]
    assert results["original-origin"]["disposition"] == ORACLE["composed_expected_altered_disposition"]
    assert results["original-origin"]["paired_comparisons"] == 0
    results["matched-origin"]["matches_condition_oracle"] = (
        results["matched-origin"]["disposition"] == ORACLE["composed_expected_altered_disposition"]
        and results["matched-origin"]["paired_comparisons"] == 0
    )
    return results


def summarize_composed(composed, report, exit_code):
    cell = composed.completed_cell(report)
    h2 = report["joint"]["effect_audit"]
    wrong, = [row for row in h2["rows"] if row.get("wrong_day_attributed_independently")]
    assert wrong["attribution"]["independently_attributed_effect"]["day"] == ORACLE["composed_h2_wrong_day"]
    assert h2["assigned"] == ORACLE["composed_h2_assignments"]
    assert h2["audit_unresolved"] == ORACLE["composed_h2_unresolved"]
    assert report["coverage"]["confirmed_attempts"] == ORACLE["composed_physical_attempts"]
    assert report["report"]["primary_disposition"] == "inconclusive"
    return {"exit": exit_code, "disposition": cell["disposition"], "paired_comparisons": len(cell["compared"]),
            "primary_inconclusive": report["report"]["primary_inconclusive"], "arms": cell["arms"],
            "delivery": report["delivery"], "physical_attempts": report["coverage"]["confirmed_attempts"]}


def main():
    binary, output = (Path(value).resolve() for value in sys.argv[1:])
    assert digest(binary.read_bytes()) == PINS["locked_release_sha256"]
    for path, pin in PINS["files"].items():
        assert digest(Path(path).read_bytes()) == pin, path
    matrix = load("matrix", DEV / "h1-delivery-matrix/replay.py")
    driver = load("delivery_driver", DEV / "stage1-batch-delivery/replay.py")
    compose = load("composition", DEV / "stage1-batch-composition/replay.py")
    raw = matrix.load()
    oracle = compose.composed.read_archive(matrix.ORACLE, "one-batch/admitted", ("oracle",))["oracle"]
    output.mkdir()
    summary = {"scope": ORACLE["scope"], "empirical_primary_credit": ORACLE["empirical_primary_credit"]}
    reference = matrix.receipt_input(raw, oracle, 1, 0, "route")
    for mode in MODES:
        folder = output / mode
        folder.mkdir()
        original = matrix.receipt_input(raw, oracle, 1, 1, mode)
        changed = move_pair(binary, driver, folder / "process", original)
        summary[mode] = case_check(binary, matrix, folder, oracle, reference, original, changed)
        if mode == "partial_preload":
            summary["composed"] = composed_check(binary, compose, folder, original, changed)
    (output / "summary.json").write_bytes(matrix.encode(summary) + b"\n")
    print(matrix.encode({"scope": summary["scope"], "route_candidate_contacts": {
        tag: cell["batch"]["candidate_contacts"] for tag, cell in summary["route"].items()},
        "matrix_altered_withheld": sum(summary[mode]["late"]["matrix"]["status"] == "withheld" for mode in MODES),
        "composed": {tag: cell["disposition"] for tag, cell in summary["composed"].items()},
        "matched_origin_passes_condition_oracle": summary["composed"]["matched-origin"]["matches_condition_oracle"]}).decode())


if __name__ == "__main__":
    main()

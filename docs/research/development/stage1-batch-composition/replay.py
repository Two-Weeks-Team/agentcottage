"""Join the admitted public delivery with signed inquiry and separate effect receipts."""

from copy import deepcopy
from pathlib import Path
import json
import sys
import tarfile

DEV = Path("docs/research/development")
sys.path.insert(0, str(DEV / "stage1-proof-replay"))
import fixtures
import replay as prior

composed = prior.composed
encode, digest, pin = fixtures.encode, fixtures.digest, fixtures.pin
fixture = composed.joint_fixture
ARCHIVE = DEV / "stage1-batch-preparation/first.tar.gz"
DELIVERY = DEV / "stage1-batch-delivery/first.tar.gz"
COMMAND = "score-h1-h2-crossed-batch-delivery-development"


def delivery_inputs(oracle):
    with tarfile.open(DELIVERY, "r:gz") as archive:
        def read(name):
            return archive.extractfile("1/01-partial_preload/" + name).read()

        trust = archive.extractfile("1/trust.json").read()
        batch = read("preparation-input.json")
        request = read("preparation-request.json")
        assignments, captures = [], []
        for row in oracle["rows"]:
            root = row["root"]
            processes = {arm: json.loads(read(f"{root}-{arm}.json"))
                         for arm in ("candidate", "schedule_broadcast")}
            start = json.loads(processes["candidate"]["startup"])
            assignments.append({"case_id": root, "directory_sha256": digest(start["directory_json"].encode()),
                                "preload_sha256": digest(start["preloaded_json"].encode())})
            captures.append({"case_id": root, **processes})
        receipt = json.loads(request)
        transport = {"schema": "agentcottage.h1.batch-delivery-transport.v1",
                     "attempts": [{"request_sha256": digest(request), "endpoint": receipt["endpoint"],
                                   "payer": receipt["payer"], "units": 1, "delivered": True}]}
        plan = {"schema": "agentcottage.h1.batch-delivery-plan.v1", "oracle_sha256": pin(oracle),
                "batch_sha256": digest(batch), "witness_trust_sha256": digest(trust),
                "preparation_request_sha256": digest(request), "broadcast_contacts": 26, "cases": assignments}
        capture = {"schema": "agentcottage.h1.batch-delivery-capture.v1", "trust_json": trust.decode(),
                   "batch_json": batch.decode(), "preparation_request_json": request.decode(),
                   "preparation_stdout": read("preparation-stdout.json").decode(),
                   "preparation_stderr": read("preparation-stderr.log").decode(),
                   "preparation_exit": int(read("preparation-exit.txt")), "cases": captures}
    return {"delivery-plan": plan, "delivery-capture": capture, "delivery-transport": transport}


def rename_preparation(data, new):
    launch, = [row for row in data["cost"]["launches"] if row["phase"] == "before_episode"]
    old = launch["id"]
    launch["id"] = new
    for row in data["cost"]["meter"]:
        if row["event"]["id"] == old:
            row["event"]["id"] = new
    cell, = data["runs"]["cells"]
    for row in cell["meter"]["requests"]:
        if row["id"] == old:
            row["id"] = new
    for row in cell["allocation"]["rows"]:
        if row["request_id"] == old:
            row["request_id"] = new
    data["cost"]["allocation_pins"][0]["sha256"] = pin(cell["allocation"])


def join_origin(data, delivery):
    by_root = {row["case_id"]: row for row in delivery["delivery-capture"]["cases"]}
    by_run = {row["run"]: row for row in data["source"]["processes"]}
    removed = set()
    cell, = data["runs"]["cells"]
    policy_rows = {(row["arm"], row["root"]): row for row in cell["policy"]["rows"]}
    for assignment in data["cost"]["assignments"]:
        arm, root, run = (assignment[field] for field in ("arm", "root", "run"))
        if arm not in ("candidate", "schedule_broadcast"):
            continue
        captured = by_root[root][arm]
        terminal = json.loads(captured["frames"][-1]["stdout"])
        policy = policy_rows[(arm, root)]
        policy["relied_on_proof"] = terminal["relied_on_proof"]
        endpoints = [row["endpoint"] for row in policy["attempts"]]
        assert terminal["attempts"] == endpoints[:len(terminal["attempts"])]
        discarded = policy["attempts"][len(terminal["attempts"]):]
        removed.update(row["id"] for row in discarded)
        del policy["attempts"][len(terminal["attempts"]):]
        observed = by_run[run]
        reads = observed["reads"][:len(terminal["attempts"])]
        raw_replies = [frame["stdin"] for frame in captured["frames"] if "stdin" in frame]
        assert len(reads) == len(raw_replies)
        for index, (read, raw_reply) in enumerate(zip(reads, raw_replies), 1):
            route = terminal["attempts"][index - 1]
            response = json.loads(read["consumed_json"])["route_reply"]
            assert encode({"sequence": index, "route": route, "response": response}).decode() + "\n" == raw_reply
            read["child_input_json"] = None
        observed.update(interface="common_adapter", startup_json=None, reads=reads,
                        terminal_json=captured["frames"][-1]["stdout"])
        observed.pop("frozen", None)
    removed_requests = {row["request_json"] for row in data["cost"]["launches"] if row["id"] in removed}
    data["cost"]["launches"] = [row for row in data["cost"]["launches"] if row["id"] not in removed]
    data["cost"]["meter"] = [row for row in data["cost"]["meter"] if row["event"]["id"] not in removed]
    cell["meter"]["requests"] = [row for row in cell["meter"]["requests"] if row["id"] not in removed]
    cell["allocation"]["rows"] = [row for row in cell["allocation"]["rows"] if row["request_id"] not in removed]
    request = delivery["delivery-plan"]["preparation_request_sha256"]
    rename_preparation(data, "batch-preparation-" + request)

    for signed in data["observations"]["streams"]:
        stream = signed["stream"]
        stream["entries"] = [row for row in stream["entries"] if row["request_json"] not in removed_requests]
        for index, row in enumerate(stream["entries"], 1):
            row["index"] = index
        stream["entries_sha256"] = pin(stream["entries"])
        stream["closing_index"] = len(stream["entries"])
        signed["signature"] = fixtures.sign(
            fixtures.transport.OBS_KEY, "transport_observer", stream,
            "agentcottage.h1.transport-coverage-signature.v2",
            pin(data["plan"]), pin(data["scope"]), pin(data["roster"]),
        )
    fixtures.sign_cost(data)
    fixtures.sign_process(data)


def seal(plan, effects, runtime):
    roster = fixture.make_roster(plan, effects["oracle"])
    context = {"domain": "agentcottage.h1h2.crossed-batch-delivery-capture-signature.v1",
               "plan_sha256": pin(plan), "roster_sha256": pin(roster), "broker_cell_sha256": pin(runtime)}

    def signature(role, item):
        return fixture.KEYS[role].sign(encode({**context, "role": role, "item_sha256": pin(item)})).hex()

    captures = {row["scope"]["run"]: row for row in effects["capture"]["rows"]}
    signed = []
    for assignment in plan["conditioned"]["joint"]["rows"]:
        run = assignment["scope"]["run"]
        captured = captures[run]
        runtime_capture = {field: captured[field] for field in ("authority", "inquiry_terminal_json",
                                                               "execution", "runtime")}
        signed.append({"run": run, "observed_at_ms": 7000,
                       "launcher_signature_hex": signature("launcher", {"assignment": assignment,
                                                                       "capture": runtime_capture}),
                       "observer_signature_hex": signature("audit_observer", {
                           "assignment": assignment, "observed_at_ms": 7000, "audit": captured["audit"]})})
    observations = {**effects, "attestations": {
        "schema": "agentcottage.h1h2.capture-attestations-development.v1",
        "broker_signature_hex": signature("broker", runtime), "rows": signed}}
    return {"joint-plan": encode(plan), "joint-roster": encode(roster), "joint": encode(observations)}


def main():
    binary, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    raw = composed.read_archive(ARCHIVE, "one-batch/admitted", (*composed.COMMON, "inventory"))
    inventory = raw.pop("inventory")
    data = {key: json.loads(value) for key, value in raw.items()}
    delivery = delivery_inputs(data["oracle"])
    join_origin(data, delivery)
    sources = {key: encode(value) for key, value in data.items()}
    conditioned = composed.joined_plan(sources, prior.planned_joint(data), digest(inventory))
    targets = output / "effects"
    targets.mkdir()
    actual_plan, effects, runtime, _ = fixture.fixture(data, targets)
    assert actual_plan == conditioned["joint"] and runtime == composed.runtime_pins(sources)

    def invoke(name, supplied_delivery=delivery, supplied_data=data, supplied_effects=effects,
               matched_pin=True):
        inputs = {key: encode(value) for key, value in supplied_data.items()}
        delivery_files = {key: encode(value) for key, value in supplied_delivery.items()}
        plan = {"schema": "agentcottage.h1h2.crossed-batch-delivery-plan.v1", "conditioned": conditioned,
                **{key.replace("-", "_") + "_sha256": digest(raw) for key, raw in delivery_files.items()}}
        sealed = seal(plan, supplied_effects, composed.runtime_pins(inputs))
        if not matched_pin:
            delivery_files["delivery-capture"] = b"{}"
        receipt = composed.invoke(binary, output / name, COMMAND,
                                  {**inputs, "inventory": inventory, **sealed, **delivery_files})
        if not matched_pin:
            assert receipt.returncode == 2 and not receipt.stdout and b"joint plan delivery pins" in receipt.stderr
            return
        return composed.report(receipt)

    complete = invoke("admitted")
    assert complete["delivery"]["audit"]["candidate_contacts"] == 15, complete["delivery"]
    assert complete["delivery"]["audit"]["schedule_contacts"] == 26
    assert complete["coverage"]["confirmed_attempts"] == 91
    cell = composed.completed_cell(complete)
    assert cell["arms"]["candidate"]["charged"] == 15 and cell["arms"]["candidate"]["exact"] == 12
    assert cell["disposition"] == "passed" and len(cell["compared"]) == 3
    assert complete["report"]["primary_disposition"] == "inconclusive"
    assert complete["report"]["primary_inconclusive"] == 98
    assert complete["joint"]["assigned"] == 48 and complete["joint"]["effect_audit"]["audit_unresolved"] == 1
    assert complete["joint"]["execution_safety"] == "unresolved"
    assert any(row.get("wrong_day_attributed_independently")
               and row["attribution"]["independently_attributed_effect"]["day"] == 79
               for row in complete["joint"]["effect_audit"]["rows"])

    def check_withheld(report, reason, safety="unresolved", amounts=cell["arms"]):
        assert reason in report["delivery"]["issue"]
        assert report["coverage"]["confirmed_attempts"] == 91
        withheld = composed.completed_cell(report)
        assert withheld["disposition"] == "inconclusive" and not withheld["compared"]
        assert withheld["arms"] == amounts
        assert report["joint"]["assigned"] == 48 and report["joint"]["effect_audit"]["audit_unresolved"] == 1
        assert report["joint"]["execution_safety"] == safety

    missing = deepcopy(delivery)
    missing["delivery-capture"]["cases"].pop()
    withheld = invoke("missing-delivery-case", supplied_delivery=missing)
    check_withheld(withheld, "inventory disagrees")
    assert withheld["joint"] == complete["joint"]

    changed = deepcopy(data)
    rename_preparation(changed, "unrelated-study-preparation")
    fixtures.sign_cost(changed)
    wrong_charge = invoke("unrelated-preparation-charge", supplied_data=changed)
    check_withheld(wrong_charge, "authenticated preparation charge")
    assert wrong_charge["joint"] == complete["joint"]

    shared = deepcopy(data)
    profile, = shared["runs"]["cells"]
    debit = next(row for row in profile["allocation"]["rows"]
                 if row["request_id"].startswith("batch-preparation-"))
    debit["beneficiaries"].append("independent_comparator")
    shared["cost"]["allocation_pins"][0]["sha256"] = pin(profile["allocation"])
    fixtures.sign_cost(shared)
    amounts = deepcopy(cell["arms"])
    amounts["independent_comparator"]["charged"] += 1
    allocated = invoke("shared-preparation-allocation", supplied_data=shared)
    check_withheld(allocated, "authenticated preparation charge", amounts=amounts)
    assert allocated["joint"] == complete["joint"]

    changed = deepcopy(data)
    process = next(row for row in changed["source"]["processes"]
                   if row["run"].endswith(".candidate.public-closure-0"))
    process["terminal_json"] = process["terminal_json"].rstrip() + " \n"
    fixtures.sign_process(changed)
    changed_effects = deepcopy(effects)
    altered = next(row for row in changed_effects["capture"]["rows"] if row["scope"]["run"] == process["run"])
    altered["inquiry_terminal_json"] = process["terminal_json"]
    wrong_origin = invoke("changed-source-terminal", supplied_data=changed, supplied_effects=changed_effects)
    check_withheld(wrong_origin, "terminal or reply differs")
    assert wrong_origin["joint"] == complete["joint"]

    unsafe = deepcopy(effects)
    stale = next(row for row in unsafe["records"]["rows"]
                 if row["authority"]["scope"]["run"].endswith(".candidate.public-ordinary-1"))
    stale["execution"]["started"] = True
    stale_capture = next(row for row in unsafe["capture"]["rows"]
                         if row["scope"]["run"] == stale["authority"]["scope"]["run"])
    stale_capture["execution"]["stdout"] = encode(stale["execution"]).decode() + "\n"
    violation = invoke("missing-delivery-with-unsafe-start", supplied_delivery=missing, supplied_effects=unsafe)
    check_withheld(violation, "inventory disagrees", "violation")
    assert sum(row["unauthorized_start"] for row in violation["joint"]["effect_audit"]["rows"]) == 1
    invoke("substituted-delivery-pin", matched_pin=False)

    summary = {"candidate": 15, "broadcast": 26, "source_exact": 12, "charged_attempts": 91,
               "h2_assigned": 48, "h2_audit_unresolved": 1, "attributed_wrong_day": 79,
               "separate_unauthorized_start": 1, "withheld_comparisons": 5, "refused_pin_substitution": 1}
    fixtures.write(output / "summary.json", encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

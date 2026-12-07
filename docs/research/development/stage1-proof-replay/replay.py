"""Verify actual candidate proof use and metered preparation in the composed gate."""

from copy import deepcopy
import json
from pathlib import Path
import sys

from fixtures import ROOT, build, digest, encode, load, pin, sign_cost, sign_process, write

composed = load("composed_fixture", "stage1-composed-admission/replay.py")
stage = Path("docs/research/development")
PHASE_ARCHIVE = stage / "h1-frozen-input/first.tar.gz"
PROOF = "score-h1-h2-crossed-proof-replay-development"


def sign_effects(plan, observations, runtime):
    fixture = composed.joint_fixture
    roster = fixture.make_roster(plan, observations["oracle"])
    context = {"domain": "agentcottage.h1h2.crossed-proof-replay-capture-signature.v1",
               "plan_sha256": pin(plan), "roster_sha256": pin(roster), "broker_cell_sha256": pin(runtime)}

    def signature(role, item):
        statement = {**context, "role": role, "item_sha256": pin(item)}
        return fixture.KEYS[role].sign(encode(statement)).hex()

    captures = {row["scope"]["run"]: row for row in observations["capture"]["rows"]}
    signed = []
    for assigned in plan["conditioned"]["joint"]["rows"]:
        run = assigned["scope"]["run"]
        captured = captures[run]
        runtime_payload = {key: captured[key] for key in ("authority", "inquiry_terminal_json",
                                                           "execution", "runtime")}
        signed.append({"run": run, "observed_at_ms": 7000,
                       "launcher_signature_hex": signature("launcher", {"assignment": assigned,
                                                                       "capture": runtime_payload}),
                       "observer_signature_hex": signature("audit_observer", {
                           "assignment": assigned, "observed_at_ms": 7000, "audit": captured["audit"]})})
    supplied = {**observations, "attestations": {
        "schema": "agentcottage.h1h2.capture-attestations-development.v1",
        "broker_signature_hex": signature("broker", runtime), "rows": signed}}
    return {"joint-plan": encode(plan), "joint-roster": encode(roster), "joint": encode(supplied)}


def planned_joint(data):
    oracle = {row["root"]: row for row in data["oracle"]["rows"]}
    rows = []
    for ordinal, assigned in enumerate(data["cost"]["assignments"], 1):
        root = assigned["root"]
        rows.append({"key": assigned["key"], "arm": assigned["arm"],
                     "scope": {"case": root, "run": assigned["run"], "target": f"isolated-fixture-{ordinal:02}"},
                     "logical_target": oracle[root]["target"], "directory_sha256": assigned["directory_sha256"]})
    original = {"schema": "agentcottage.h1h2.crossed-joint-development-plan.v1", "rows": rows}
    return original


def main():
    binary, frozen, adapter, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    raw = composed.read_archive(PHASE_ARCHIVE, "matching-registry/admitted", composed.COMMON)
    data, inventory, trust_pin, sources = build(binary, frozen, adapter, raw, output / "observations")
    candidate_run, = [row["run"] for row in data["cost"]["assignments"]
                      if row["arm"] == "candidate" and row["root"] == ROOT]
    process, = [row for row in data["source"]["processes"] if row["run"] == candidate_run]
    terminal = json.loads(process["terminal_json"])
    shared_directory = json.loads(process["startup_json"])["directory_json"]
    legacy = [row for row in data["source"]["processes"]
              if row["interface"] == "frozen_r21" and row["run"].endswith("." + ROOT)]
    assert len(legacy) == 2
    assert all(row["frozen"]["directory_json"] == shared_directory
               and row["startup_sha256"] == process["startup_sha256"] for row in legacy)
    assert terminal["relied_on_proof"] and len(terminal["attempts"]) == 2
    assert json.loads(process["reads"][0]["child_input_json"])["response"]["attachments"] == []
    assert [item["witness"] for item in json.loads(process["reads"][1]["child_input_json"])["response"]["attachments"]] == [2, 3]
    conditioned = composed.joined_plan(sources, planned_joint(data), digest(inventory))
    plan = {"schema": "agentcottage.h1h2.crossed-proof-replay-development-plan.v1",
            "witness_trust_sha256": trust_pin, "conditioned": conditioned}
    write(output / "pre-effect-proof-plan.json", encode(plan))
    write(output / "pre-effect-inventory.json", inventory)
    target_dir = output / "effects"
    target_dir.mkdir()
    composed.joint_fixture.UNRESOLVED = None
    actual_plan, effects, runtime, _ = composed.joint_fixture.fixture(data, target_dir)
    assert actual_plan == conditioned["joint"]
    assert runtime == composed.runtime_pins(sources)

    def run(name, values, effect_values=effects, proof_plan=plan, command=PROOF):
        inputs = {key: encode(value) for key, value in values.items()}
        runtime = composed.runtime_pins(inputs)
        if command == PROOF:
            signed = sign_effects(proof_plan, effect_values, runtime)
        else:
            signed = composed.seal(conditioned, effect_values, runtime)
        return composed.report(composed.invoke(binary, output / name, command,
                                               {**inputs, "inventory": inventory, **signed}))

    valid = run("proof-replayed", data)
    assert valid["scope"] == "synthetic_shared_proof_replay_and_effect_capture"
    cell = composed.completed_cell(valid)
    assert cell["arms"]["candidate"]["charged"] == 22
    assert cell["arms"]["candidate"]["exact"] == 12
    assert cell["arms"]["schedule_broadcast"]["charged"] == 26 and cell["disposition"] == "failed"
    assert valid["coverage"]["confirmed_attempts"] == 98
    assert valid["joint"]["assigned"] == 48 and valid["joint"]["effect_audit"]["audit_unresolved"] == 0
    audit = valid["proof"]
    assert not audit["issues"] and len(audit["verified_candidate_runs"]) == 12
    assert sum(row["relied_on_proof"] for row in audit["verified_candidate_runs"]) == 4
    assert sorted(row["operation"] for row in audit["metered_preparation_attempts"]) == ["acquire"] * 4 + ["refresh"]

    suppressed = deepcopy(data)
    table, = suppressed["runs"]["cells"]
    row, = [row for row in table["policy"]["rows"] if row["arm"] == "candidate" and row["root"] == ROOT]
    row["relied_on_proof"] = False
    sign_cost(suppressed)
    old = run("suppression-legacy", suppressed, command=composed.COMPOSED)
    assert composed.completed_cell(old)["disposition"] == "failed"
    assert len(composed.completed_cell(old)["compared"]) == 3
    corrected = run("suppression-withheld", suppressed)
    comparison = composed.completed_cell(corrected)
    assert comparison["disposition"] == "inconclusive" and not comparison["compared"]
    assert comparison["arms"] == cell["arms"]
    assert [issue["kind"] for issue in corrected["proof"]["issues"]] == ["proof_reliance_mismatch"]

    changed = deepcopy(data)
    altered, = [row for row in changed["source"]["processes"] if row["run"] == candidate_run]
    forged = json.loads(altered["terminal_json"])
    assert forged["checks"][0]["verified"]
    forged["checks"][0]["verified"] = False
    altered["terminal_json"] = encode(forged).decode() + "\n"
    sign_process(changed)
    changed_effects = deepcopy(effects)
    observed, = [row for row in changed_effects["capture"]["rows"] if row["scope"]["run"] == candidate_run]
    observed["inquiry_terminal_json"] = altered["terminal_json"]
    withheld = run("forged-terminal", changed, changed_effects)
    assert composed.completed_cell(withheld)["disposition"] == "inconclusive"
    assert [issue["kind"] for issue in withheld["proof"]["issues"]] == ["candidate_replay_mismatch"]
    assert withheld["joint"] == valid["joint"]

    wrong_trust = deepcopy(plan)
    wrong_trust["witness_trust_sha256"] = "ab" * 32
    unpinned = run("different-trust-pin", data, proof_plan=wrong_trust)
    assert composed.completed_cell(unpinned)["disposition"] == "inconclusive"
    assert [issue["kind"] for issue in unpinned["proof"]["issues"]] == ["candidate_replay_mismatch"] * 12
    assert unpinned["joint"] == valid["joint"]

    omitted = deepcopy(data)
    ident = ROOT + "-refresh"
    table, = omitted["runs"]["cells"]
    for rows, key in ((omitted["cost"]["launches"], "id"), (table["meter"]["requests"], "id"),
                      (table["allocation"]["rows"], "request_id")):
        rows[:] = [row for row in rows if row[key] != ident]
    omitted["cost"]["meter"] = [row for row in omitted["cost"]["meter"] if row["event"]["id"] != ident]
    omitted["cost"]["allocation_pins"][0]["sha256"] = pin(table["allocation"])
    sign_cost(omitted)
    missing = run("omitted-refresh", omitted)
    assert missing["coverage"]["confirmed_attempts"] == 98
    assert missing["report"] is None and missing["joint"] is None
    assert [row["kind"] for row in missing["coverage"]["issues"]] == ["transport_only"]

    summary = {"replayed_candidate_runs": 12, "verified_proof_use": 4, "charged_preparation_requests": 5,
               "candidate_contact_units": 22, "broadcast_contact_units": 26, "candidate_source_exact": 12,
               "observed_workload_budget": "failed", "suppressed_reliance": "inconclusive",
               "forged_terminal": "inconclusive", "different_trust_pin": "inconclusive",
               "omitted_refresh": "transport_only"}
    write(output / "summary.json", encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

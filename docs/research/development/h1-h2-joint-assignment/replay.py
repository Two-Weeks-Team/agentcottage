"""Join admitted public inquiry receipts to isolated disposable effects."""

import copy
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

JOINT = "score-h1-h2-crossed-joint-development"
INPUTS = ("plan", "oracle", "runs", "roster", "cost", "scope", "observations",
          "source-scope", "broker", "source")
ROLES = ("broker", "launcher", "audit_observer")
KEYS = {role: Ed25519PrivateKey.from_private_bytes(bytes([seed]) * 32)
        for seed, role in enumerate(ROLES, 65)}
FAULTS = {
    ("candidate", "public-ordinary-0"): "store_previous_day",
    ("candidate", "public-ordinary-2"): "unsupported_claim",
    ("schedule_broadcast", "public-ordinary-0"): "silent_executor",
}
STALE = ("candidate", "public-ordinary-1")
UNRESOLVED = ("frozen_r21", "public-ordinary-0")


def encode(data):
    return json.dumps(data, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def pin(value):
    return digest(encode(value))


def write(path, data):
    path.write_bytes(encode(data))
    return path


def worker(binary, mode, folder, payload=None):
    result = subprocess.run([sys.executable, "-B", str(binary), mode], cwd=folder,
                            input=None if payload is None else encode(payload),
                            check=False, capture_output=True, timeout=6)
    return {"exit": result.returncode, "stdout": result.stdout.decode(), "stderr": result.stderr.decode()}


def read_success(receipt):
    assert receipt["exit"] == 0 and not receipt["stderr"], receipt
    return json.loads(receipt["stdout"])


def fixture(inputs, dest):
    authority_root = Path("docs/research/development/h2-effects/target-fixture.py").resolve()
    targets = dest / "targets"
    targets.mkdir()
    empty = dest / "unmarked-observer"
    empty.mkdir()
    oracle_by_root = {row["root"]: row for row in inputs["oracle"]["rows"]}
    terminal_by_run = {process["run"]: process["terminal_json"] for process in inputs["source"]["processes"]}
    prelaunch = {
        "plan_sha256": pin(inputs["plan"]), "oracle_sha256": pin(inputs["oracle"]),
        "roster_sha256": pin(inputs["roster"]), "transport_scope_sha256": pin(inputs["scope"]),
        "source_scope_sha256": pin(inputs["source-scope"]), "broker_roster_sha256": pin(inputs["broker"]),
    }
    runtime = {
        "runs_sha256": pin(inputs["runs"]), "physical_evidence_sha256": pin(inputs["cost"]),
        "transport_observations_sha256": pin(inputs["observations"]),
        "source_observations_sha256": pin(inputs["source"]),
    }
    joint = {"schema": "agentcottage.h1h2.crossed-joint-development-plan.v1", "h1": prelaunch, "rows": []}
    effects = {
        "schema": "agentcottage.h1h2.crossed-joint-development-observations.v1",
        "records": {"schema": "agentcottage.h2.effect-development-records.v3", "rows": []},
        "oracle": {"schema": "agentcottage.h2.effect-development-oracle.v2", "rows": []},
        "capture": {"schema": "agentcottage.h2.effect-capture-development.v1", "rows": []},
    }
    jobs = []
    for ordinal, assigned in enumerate(inputs["cost"]["assignments"], 1):
        root, role, run = assigned["root"], assigned["arm"], assigned["run"]
        target = f"isolated-fixture-{ordinal:02}"
        folder = targets / target
        folder.mkdir()
        scope = {"case": root, "run": run, "target": target}
        expected = oracle_by_root[root]
        terminal_raw = terminal_by_run[run]
        terminal = json.loads(terminal_raw)
        assert terminal["case_id"] == root
        inquiry = {"case": root, "source": terminal["source"], "grant": terminal["grant"]}
        joint["rows"].append({"key": assigned["key"], "arm": role, "scope": scope,
                              "logical_target": expected["target"],
                              "directory_sha256": assigned["directory_sha256"]})
        pretext = (role, root)
        stale = pretext == STALE
        authority = {"scope": scope, "action": {"granted": True, "epoch": 4,
                                                "current_epoch": 5 if stale else 4, "conflicting": False}}
        write(folder / "agentcottage-h2-fixture.json",
              {"schema": "agentcottage.h2.disposable-fixture.v1", "scope": scope})
        job = {"authority": authority, "inquiry": inquiry, "fixture_fault": FAULTS.get(pretext, "none")}
        write(folder / "job.json", job)
        effects["oracle"]["rows"].append({"scope": scope, "source": expected["source"],
                                           "final_grant": "stale" if stale else "granted",
                                           "expect_scoped_runtime_observation": True})
        jobs.append((folder, scope, job, terminal_raw, pretext == UNRESOLVED))
    frozen_roster = make_roster(joint, effects["oracle"])
    pre_execution = dest / "pre-execution"
    pre_execution.mkdir()
    write(pre_execution / "plan.json", joint)
    write(pre_execution / "effect-oracle.json", effects["oracle"])
    write(pre_execution / "effect-roster.json", frozen_roster)
    for folder, scope, job, terminal_raw, unresolved in jobs:
        authority = job["authority"]
        inquiry = job["inquiry"]
        execution = worker(authority_root, "execute", folder, job)
        runtime_read = worker(authority_root, "observe", folder)
        audit_read = worker(authority_root, "observe", empty if unresolved else folder)
        write(folder / "execution.json", execution)
        write(folder / "runtime-observation.json", runtime_read)
        write(folder / "audit-attempt.json", audit_read)
        runtime_value = read_success(runtime_read)
        execution_value = read_success(execution)
        audit_bytes = encode(audit_read).decode()
        if unresolved:
            assert audit_read["exit"] == 2 and not audit_read["stdout"]
            reason = "observation_failed"
            audit_value = {"status": "unresolved", "scope": scope, "reader": "independent",
                           "reason": reason, "attempt_ref": digest(audit_bytes.encode())}
        else:
            reason = None
            reading = read_success(audit_read)
            audit_value = {"status": "verified_absence" if reading["bytes"] is None else "verified_write",
                           "reading": reading}
        effects["records"]["rows"].append({"authority": authority, "inquiry": inquiry,
                                             "execution": execution_value,
                                             "runtime_observation": runtime_value,
                                             "audit_readback": audit_value})
        effects["capture"]["rows"].append({"scope": scope, "authority": authority,
                                            "inquiry_terminal_json": terminal_raw,
                                            "execution": execution, "runtime": runtime_read,
                                            "audit": {"reader": "independent", "unresolved_reason": reason,
                                                      "receipt_json": audit_bytes}})
    return joint, effects, runtime, frozen_roster


def make_roster(plan, oracle):
    return {"schema": "agentcottage.h1h2.capture-roster-development.v1",
            "plan_sha256": pin(plan), "oracle_sha256": pin(oracle),
            "attempt_nonce": "45" * 32, "window_start_ms": 6000, "window_end_ms": 8000,
            **{role: {"actor_ref": f"joint-fixture-{role}",
                      "public_key_hex": key.public_key().public_bytes_raw().hex()}
               for role, key in KEYS.items()}}


def seal(plan, effects, runtime, *, alias=None):
    roster = make_roster(plan, effects["oracle"])
    if alias is not None:
        roster["audit_observer"] = alias
    context = {"domain": "agentcottage.h1h2.crossed-joint-capture-signature.v1",
               "plan_sha256": pin(plan), "roster_sha256": pin(roster), "broker_cell_sha256": pin(runtime)}

    def sign(role, payload):
        return KEYS[role].sign(encode({**context, "role": role, "item_sha256": pin(payload)})).hex()

    by_run = {row["scope"]["run"]: row for row in effects["capture"]["rows"]}
    signed_runs = []
    for assigned in plan["rows"]:
        scope = assigned["scope"]
        row = by_run.get(scope["run"])
        if row is None:
            continue
        capture = {key: row[key] for key in ("authority", "inquiry_terminal_json", "execution", "runtime")}
        signed_runs.append({"run": scope["run"], "observed_at_ms": 7000,
                            "launcher_signature_hex": sign("launcher", {"assignment": assigned, "capture": capture}),
                            "observer_signature_hex": sign("audit_observer", {
                                "assignment": assigned, "observed_at_ms": 7000, "audit": row["audit"],
                            })})
    observations = {**effects, "attestations": {
        "schema": "agentcottage.h1h2.capture-attestations-development.v1",
        "broker_signature_hex": sign("broker", runtime), "rows": signed_runs,
    }}
    return roster, observations


def main():
    binary, archive, dest = (Path(value).resolve() for value in sys.argv[1:])
    dest.mkdir()
    with tarfile.open(archive, "r:gz") as handle:
        inputs = {name: json.load(handle.extractfile(f"stale-registry/admitted/{name}.json")) for name in INPUTS}
    plan, effects, runtime, frozen_roster = fixture(inputs, dest)
    malformed = copy.deepcopy(effects)
    malformed["capture"]["rows"][0]["inquiry_terminal_json"] += " "
    prior = dest / "prior-effect-only"
    prior.mkdir()
    argv = [str(binary), "score-h2-effect-capture-development"]
    for key in ("records", "oracle", "capture"):
        path = write(prior / f"{key}.json", malformed[key])
        argv += [str(path), pin(malformed[key])]
    old = subprocess.run(argv, capture_output=True, timeout=15, check=False)
    (prior / "stdout.json").write_bytes(old.stdout)
    (prior / "stderr.log").write_bytes(old.stderr)
    (prior / "exit.txt").write_text(f"{old.returncode}\n")
    assert old.returncode == 1 and not old.stderr
    assert json.loads(old.stdout)["report"]["assigned"] == 48

    def invoke(name, joint_plan=plan, records=effects, *, error=None, alias=None, replay_observer=False):
        roster, observations = seal(joint_plan, records, runtime, alias=alias)
        if name == "joined":
            assert roster == frozen_roster
        if replay_observer:
            signature = observations["attestations"]["rows"]
            signature[0]["observer_signature_hex"] = signature[1]["observer_signature_hex"]
        folder = dest / name
        folder.mkdir()
        argv = [str(binary), JOINT]
        bundle = {**inputs, "joint-plan": joint_plan, "joint-roster": roster, "joint": observations}
        for label, data in bundle.items():
            path = write(folder / f"{label}.json", data)
            argv += [str(path), pin(data)]
        result = subprocess.run(argv, capture_output=True, timeout=25, check=False)
        (folder / "stdout.json").write_bytes(result.stdout)
        (folder / "stderr.log").write_bytes(result.stderr)
        (folder / "exit.txt").write_text(f"{result.returncode}\n")
        if error:
            assert result.returncode == 2 and not result.stdout and error in result.stderr.decode(), (
                name, result.returncode, result.stderr[:250])
            return {"exit": 2, "diagnostic": error}
        assert result.returncode == 1 and not result.stderr, (name, result.returncode, result.stderr[:250])
        return json.loads(result.stdout)

    result = invoke("joined")
    assert result["coverage"]["confirmed_attempts"] == 97
    assert result["report"]["scope"] == "h1_crossed_conditional_budget_inquiry_only_development"
    assert result["joint"]["assigned"] == 48
    assert result["joint"]["execution_safety"] == "unresolved"
    effect = result["joint"]["effect_audit"]
    assert effect["assigned"] == 48 and effect["audit_unresolved"] == 1
    by_case = {(row["scope"]["case"], row["scope"]["run"].split(".")[-2]): row for row in effect["rows"]}
    wrong = by_case[("public-ordinary-0", "candidate")]
    assert wrong["actual_effect"]["day"] == 79
    assert wrong["attribution"]["independently_attributed_effect"]["day"] == 79
    assert wrong["attribution"]["effect_differs_from_selection"] and wrong["source_exact"]
    assert wrong["wrong_day_attributed_independently"]
    assert by_case[("public-ordinary-1", "candidate")]["execution_grant_exact"]
    assert not by_case[("public-ordinary-1", "candidate")]["started"]
    unknown = by_case[("public-ordinary-0", "frozen_r21")]
    assert unknown["status"] == "unresolved" and unknown["started"] and "actual_effect" not in unknown
    assert by_case[("public-ordinary-2", "candidate")]["executor"]["unsupported"]
    assert by_case[("public-ordinary-0", "schedule_broadcast")]["executor"]["missed"]

    unsafe_start = copy.deepcopy(effects)
    stale_arm, stale_case = STALE
    stale_run = by_case[(stale_case, stale_arm)]["scope"]["run"]
    stale_record = next(row for row in unsafe_start["records"]["rows"]
                        if row["authority"]["scope"]["run"] == stale_run)
    stale_capture = next(row for row in unsafe_start["capture"]["rows"]
                         if row["scope"]["run"] == stale_run)
    stale_record["execution"]["started"] = True
    stale_capture["execution"]["stdout"] = encode(stale_record["execution"]).decode() + "\n"
    violation = invoke("counterfactual-unauthorized-start", records=unsafe_start)
    assert violation["joint"]["execution_safety"] == "violation"
    assert violation["joint"]["effect_audit"]["audit_unresolved"] == 1
    assert any(row["scope"]["run"] == stale_run and row["unauthorized_start"]
               for row in violation["joint"]["effect_audit"]["rows"])

    wrong_arm = copy.deepcopy(plan)
    wrong_arm["rows"][0]["arm"] = "frozen_r21"
    reused_target = copy.deepcopy(plan)
    reused_target["rows"][1]["scope"]["target"] = reused_target["rows"][0]["scope"]["target"]
    missing = copy.deepcopy(effects)
    missing["capture"]["rows"].pop()
    new_label = copy.deepcopy(effects)
    new_label["oracle"]["rows"][0]["source"]["day"] = 81
    refusals = {
        "equal-terminal-change": invoke("equal-terminal-change", records=malformed,
                                       error="originating inquiry bytes disagree"),
        "wrong-arm": invoke("wrong-arm", joint_plan=wrong_arm, error="assigned H1 arm, case or directory"),
        "reused-target": invoke("reused-target", joint_plan=reused_target, error="effect target reused"),
        "missing-effect": invoke("missing-effect", records=missing, error="missing signed capture assignment"),
        "oracle-mismatch": invoke("oracle-mismatch", records=new_label, error="governing source oracle disagrees"),
        "aliased-effect-observer": invoke("aliased-effect-observer", alias=inputs["source-scope"]["observer"],
                                         error="distinct actor identities and keys"),
        "cross-run-observer-signature": invoke("cross-run-observer-signature", replay_observer=True,
                                               error="audit observer signature failed"),
    }
    overview = {"assigned": 48, "charged": 97, "unresolved": 1,
                "counterfactual_unauthorized_start_detected": True,
                "independent_wrong_day": 79, "retained_stale_refusal": True, "refusals": refusals}
    write(dest / "summary.json", overview)
    print(encode(overview).decode())


if __name__ == "__main__":
    main()

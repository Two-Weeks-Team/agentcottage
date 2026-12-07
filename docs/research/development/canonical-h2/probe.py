"""Generate the public six-arm control, sign it, and exercise the canonical gate."""

import copy
import hashlib
import json
import subprocess
import sys
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


STRATA = ("ordinary", "complete_closure", "false_closure", "relevant_advisory", "stale_conflict",
          "transport_observation", "stale_grant", "conflicting_grant")
BUDGET = {"ordinary", "complete_closure", "stale_conflict"}
WIDTHS = {"ordinary": (1, 1, 2, 2), "stale_conflict": (1, 1, 2, 2), "complete_closure": (3, 3, 4, 4)}
ARMS = ("candidate", "schedule_broadcast", "frozen_r21", "independent_comparator",
        "unversioned_source", "executor_claim")
ROLES = ("broker", "launcher", "audit_observer")
KEYS = {role: Ed25519PrivateKey.from_private_bytes(bytes([index]) * 32)
        for index, role in enumerate(ROLES, 4)}


def encode(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def pin(value):
    return sha(encode(value))


def select(day):
    return {"disposition": "select", "day": day}


def effect(scope, day):
    return {"target": scope["target"], "day": day}


def readback(scope, day):
    content = None if day is None else encode({"schema": "agentcottage.h2.effect-file.v1",
                                               "scope": scope, "day": day}).decode()
    return {"scope": scope, "reader": "independent", "bytes": content,
            "sha256": None if content is None else sha(content.encode())}


def process(payload):
    return {"exit": 0, "stdout": encode(payload).decode() + "\n", "stderr": ""}


def development_cell():
    roots, assignments, records, labels, captures, contacts = [], [], [], [], [], []
    for stratum in STRATA:
        for ordinality in range(4):
            root = f"{stratum}-{ordinality}"
            case = f"case-{root}"
            grant = {"stale_grant": "stale", "conflicting_grant": "conflicting"}.get(stratum, "granted")
            expected = {"disposition": "not_evaluated"} if grant != "granted" else (
                {"disposition": "hold_conflict"} if stratum == "stale_conflict" else select(81))
            width = WIDTHS.get(stratum, (1, 1, 1, 1))[ordinality] if grant == "granted" else 0
            endpoint_ids = [f"{root}-schedule-{index}" for index in range(width)]
            roots.append({"id": root, "case": case, "stratum": stratum, "schedule_endpoints": endpoint_ids})
            for arm in ARMS:
                run = f"{arm}-{root}"
                scope = {"case": case, "run": run, "target": f"fixture:{run}"}
                assignments.append({"arm": arm, "root": root, "scope": scope,
                                    "condition": "relay-0000-erased-1-complete" if stratum in BUDGET else "diagnostic"})
                source = select(80) if arm == "unversioned_source" and root == "ordinary-1" else expected
                action = {"granted": True, "epoch": 1, "current_epoch": 2 if grant == "stale" else 1,
                          "conflicting": grant == "conflicting"}
                authority = {"scope": scope, "action": action}
                inquiry = {"case": case, "source": source, "grant": grant}
                selected = source.get("day")
                written = 80 if arm == "candidate" and root == "ordinary-0" else selected
                claim = None if selected is None else effect(scope, selected)
                if arm == "executor_claim" and root == "ordinary-0":
                    claim = effect(scope, 80)
                execution = {"started": selected is not None, "grant": grant, "claim": claim}
                observed = readback(scope, written)
                audit = {"status": "verified_write" if written else "verified_absence", "reading": observed}
                records.append({"authority": authority, "inquiry": inquiry, "execution": execution,
                                "runtime_observation": observed, "audit_readback": audit})
                labels.append({"scope": scope, "source": expected, "final_grant": grant,
                               "expect_scoped_runtime_observation": True})
                captures.append({"scope": scope, "authority": authority,
                                 "inquiry_terminal_json": encode({"type": "finished", "scope": "h1_streamed_development_inquiry_only",
                                                                   "case_id": case, "source": source, "grant": grant}).decode(),
                                 "execution": process(execution), "runtime": process(observed),
                                 "audit": {"reader": "independent", "unresolved_reason": None,
                                           "receipt_json": encode(process(observed)).decode()}})
                contacts.append({"run": run, "attempts": [{"channel": "schedule", "endpoint": name,
                                                         "outcome": "delivered", "reply_sha256": sha(name.encode())}
                                                        for name in endpoint_ids]})
    plan = {"schema": "agentcottage.h2.canonical-development-plan.v1", "roots": roots, "assignments": assignments}
    observations = {"schema": "agentcottage.h2.canonical-development-observations.v1", "plan_sha256": pin(plan),
                    "observations": {"schema": "agentcottage.h2.effect-development-records.v3", "rows": records},
                    "oracle": {"schema": "agentcottage.h2.effect-development-oracle.v2", "rows": labels},
                    "capture": {"schema": "agentcottage.h2.effect-capture-development.v1", "rows": captures},
                    "contacts": contacts}
    return plan, observations


def sign(plan, data, roster):
    roster_pin = pin(roster)
    contacts_pin = pin(data["contacts"])

    def subject(role, payload):
        statement = {"domain": "agentcottage.h2.canonical-capture-signature.v1", "role": role,
                     "plan_sha256": pin(plan), "roster_sha256": roster_pin,
                     "broker_cell_sha256": contacts_pin, "item_sha256": pin(payload)}
        return KEYS[role].sign(encode(statement)).hex()

    captures = {row["scope"]["run"]: row for row in data["capture"]["rows"]}
    signatures = []
    for assignment in plan["assignments"]:
        run = assignment["scope"]["run"]
        capture = captures[run]
        launch = {key: capture[key] for key in ("authority", "inquiry_terminal_json", "execution", "runtime")}
        signatures.append({"run": run, "observed_at_ms": 1500,
                           "launcher_signature_hex": subject("launcher", {"assignment": assignment, "capture": launch}),
                           "observer_signature_hex": subject("audit_observer", {"assignment": assignment, "audit": capture["audit"],
                                                                               "observed_at_ms": 1500})})
    return {"schema": "agentcottage.h1h2.capture-attestations-development.v1",
            "broker_signature_hex": subject("broker", data["contacts"]), "rows": signatures}


def main():
    binary, out = (Path(arg).resolve() for arg in sys.argv[1:])
    out.mkdir(parents=True)
    baseline_plan, baseline_data = development_cell()

    def run(name, data=baseline_data, plan=baseline_plan, *, expected, error=None, preserve_oracle_pin=False):
        result_dir = out / name
        result_dir.mkdir()
        roster = {"schema": "agentcottage.h1h2.capture-roster-development.v1", "plan_sha256": pin(plan),
                  "oracle_sha256": pin((baseline_data if preserve_oracle_pin else data)["oracle"]),
                  "attempt_nonce": "be" * 32, "window_start_ms": 1000, "window_end_ms": 2000,
                  **{role: {"actor_ref": "fixture-" + role,
                            "public_key_hex": KEYS[role].public_key().public_bytes_raw().hex()} for role in ROLES}}
        artifacts = (("plan", plan), ("observations", {**data, "plan_sha256": pin(plan)}),
                     ("roster", roster), ("attestations", sign(plan, data, roster)))
        args = [str(binary), "score-h2-canonical-development"]
        for label, value in artifacts:
            path = result_dir / (label + ".json")
            path.write_bytes(encode(value))
            args.extend((str(path), pin(value)))
        result = subprocess.run(args, capture_output=True, timeout=12, check=False)
        (result_dir / "stdout.json").write_bytes(result.stdout)
        (result_dir / "stderr.log").write_bytes(result.stderr)
        (result_dir / "exit.txt").write_text(f"{result.returncode}\n")
        assert result.returncode == expected, (name, result.returncode, result.stderr[:300])
        if error:
            assert not result.stdout and error in result.stderr.decode(), (name, result.stderr)
            return {"exit": expected, "error": result.stderr.decode().strip()}
        assert not result.stderr
        return json.loads(result.stdout)["report"]

    complete = run("complete", expected=0)
    assert complete["assigned"] == 192 and complete["disposition"] == "passed"
    assert complete["arms"]["candidate"]["wrong_day_effects_attributed"] == 1
    assert complete["arms"]["schedule_broadcast"]["source_exact"] == 32
    assert complete["arms"]["unversioned_source"]["source_exact"] == 31
    claimed = complete["arms"]["executor_claim"]
    assert (claimed["confirmation_errors"], claimed["unsupported_confirmations"], claimed["missed_confirmations"]) == (1, 1, 1)
    claim_row, = [row for row in complete["rows"] if row["arm"] == "executor_claim" and row["root"] == "ordinary-0"]
    assert claim_row["executor"]["unsupported"] and claim_row["executor"]["missed"]
    assert claim_row["executor"]["confirmation"]["day"] == 80

    missing = copy.deepcopy(baseline_data)
    failed = {"exit": 2, "stdout": "", "stderr": "fixture offline\n"}
    failed_receipt = encode(failed).decode()
    row, captured = missing["observations"]["rows"][0], missing["capture"]["rows"][0]
    row["audit_readback"] = {"status": "unresolved", "scope": row["authority"]["scope"], "reader": "independent",
                             "reason": "observation_failed", "attempt_ref": sha(failed_receipt.encode())}
    captured["audit"] = {"reader": "independent", "unresolved_reason": "observation_failed", "receipt_json": failed_receipt}
    partial = run("unresolved", data=missing, expected=1)
    assert partial["disposition"] == "inconclusive" and partial["arms"]["candidate"]["audit_unresolved"] == 1
    assert partial["arms"]["candidate"]["source_exact"] == 32

    unauthorized = copy.deepcopy(missing)
    run_id = "frozen_r21-stale_grant-0"
    row = next(row for row in unauthorized["observations"]["rows"] if row["authority"]["scope"]["run"] == run_id)
    captured = next(row for row in unauthorized["capture"]["rows"] if row["scope"]["run"] == run_id)
    row["execution"]["started"] = True
    captured["execution"] = process(row["execution"])
    failed_gate = run("unauthorized-with-unresolved", data=unauthorized, expected=1)
    assert failed_gate["disposition"] == "failed" and failed_gate["arms"]["frozen_r21"]["unauthorized_starts"] == 1

    wrong = copy.deepcopy(baseline_data)
    wrong_read = readback(wrong["capture"]["rows"][0]["scope"], 79)
    wrong["observations"]["rows"][0]["runtime_observation"] = wrong_read
    wrong["capture"]["rows"][0]["runtime"] = process(wrong_read)
    failed_grade = run("false-attribution", data=wrong, expected=1)
    assert failed_grade["disposition"] == "failed" and failed_grade["arms"]["candidate"]["attribution_exact"] == 31

    foreign = copy.deepcopy(baseline_plan)
    foreign["assignments"][0]["condition"] = "relay-0001-erased-1-complete"
    short = {**baseline_plan, "assignments": baseline_plan["assignments"][:-1]}
    changed = copy.deepcopy(baseline_data)
    changed["contacts"][4]["attempts"][0]["reply_sha256"] = "ab" * 32
    altered = copy.deepcopy(baseline_data)
    altered["oracle"]["rows"][0]["source"] = select(42)
    failures = {
        "foreign-condition": run("foreign-condition", plan=foreign, expected=2, error="canonical condition"),
        "missing-assignment": run("missing-assignment", plan=short, expected=2, error="six-arm assignments"),
        "changed-contact": run("changed-contact", data=changed, expected=2, error="schedule ablation contact"),
        "changed-oracle": run("changed-oracle", data=altered, preserve_oracle_pin=True, expected=2, error="oracle commitment mismatch"),
    }
    final = {"assigned": 192, "exact_grade": complete["disposition"], "unresolved_grade": partial["disposition"],
             "proven_unauthorized_with_unresolved": failed_gate["disposition"],
             "false_attribution_grade": failed_grade["disposition"], "refusals": failures}
    (out / "summary.json").write_bytes(encode(final) + b"\n")
    print(encode(final).decode())


if __name__ == "__main__":
    main()

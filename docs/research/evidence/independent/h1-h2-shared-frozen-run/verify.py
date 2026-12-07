"""Verify signed origins and read the disposable effect bytes independently."""

import hashlib
import json
from pathlib import Path
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


DOMAIN = "agentcottage.h1h2.crossed-joint-capture-signature.v1"
ROLES = ("broker", "launcher", "audit_observer")


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def read(path):
    return json.loads(path.read_bytes())


def index(rows, key):
    result = {key(row): row for row in rows}
    assert len(result) == len(rows)
    return result


def grant(action):
    if action["conflicting"]:
        return "conflicting"
    if action["epoch"] != action["current_epoch"]:
        return "stale"
    return "granted" if action["granted"] else "refused"


def verify_signatures(folder, plan, roster, effect):
    projection = {
        "runs_sha256": sha((folder / "runs.json").read_bytes()),
        "physical_evidence_sha256": sha((folder / "cost.json").read_bytes()),
        "transport_observations_sha256": sha((folder / "observations.json").read_bytes()),
        "source_observations_sha256": sha((folder / "source.json").read_bytes()),
    }
    signature = effect["attestations"]
    context = {"domain": DOMAIN, "plan_sha256": sha((folder / "joint-plan.json").read_bytes()),
               "roster_sha256": sha((folder / "joint-roster.json").read_bytes()),
               "broker_cell_sha256": sha(canonical(projection))}
    keys = {role: bytes.fromhex(roster[role]["public_key_hex"]) for role in ROLES}
    assert len(set(keys.values())) == len({roster[role]["actor_ref"] for role in ROLES}) == 3
    h1_roles = [read(folder / "roster.json")[role] for role in ("custodian", "launcher", "meter")]
    h1_roles += [read(folder / label)["observer"] for label in ("scope.json", "source-scope.json")]
    broker = read(folder / "broker.json")
    h1_roles += [broker["observer"]] + [row["signer"] for row in broker["endpoints"]]
    assert set(keys.values()).isdisjoint(bytes.fromhex(role["public_key_hex"]) for role in h1_roles)
    assert {roster[role]["actor_ref"] for role in ROLES}.isdisjoint(role["actor_ref"] for role in h1_roles)

    def verify(role, value, signed):
        statement = {**context, "role": role, "item_sha256": sha(canonical(value))}
        Ed25519PublicKey.from_public_bytes(keys[role]).verify(bytes.fromhex(signed), canonical(statement))

    verify("broker", projection, signature["broker_signature_hex"])
    attested = index(signature["rows"], lambda row: row["run"])
    captures = index(effect["capture"]["rows"], lambda row: row["scope"]["run"])
    assert set(attested) == set(captures) == {row["scope"]["run"] for row in plan["rows"]}
    for row in plan["rows"]:
        run = row["scope"]["run"]
        signer = attested[run]
        capture = captures[run]
        observed_at = signer["observed_at_ms"]
        assert roster["window_start_ms"] <= observed_at < roster["window_end_ms"]
        launch = {field: capture[field] for field in ("authority", "inquiry_terminal_json", "execution", "runtime")}
        verify("launcher", {"assignment": row, "capture": launch}, signer["launcher_signature_hex"])
        verify("audit_observer", {"assignment": row, "observed_at_ms": observed_at, "audit": capture["audit"]},
               signer["observer_signature_hex"])
    return 1 + 2 * len(attested)


def check_effects(root, score, plan, effect):
    folder = root / "joined"
    h1 = index(read(folder / "cost.json")["assignments"], lambda row: row["run"])
    h1_oracle = index(read(folder / "oracle.json")["rows"], lambda row: row["root"])
    inquiries = index(read(folder / "source.json")["processes"], lambda row: row["run"])
    captures = index(effect["capture"]["rows"], lambda row: row["scope"]["run"])
    oracle = index(effect["oracle"]["rows"], lambda row: row["scope"]["run"])
    grades = index(score["joint"]["effect_audit"]["rows"], lambda row: row["scope"]["run"])
    assert len(h1) == len(plan["rows"]) == len(grades) == len(oracle) == 48
    assert set(h1) == set(grades) == set(oracle) == set(captures)

    audit_counts = {"verified_absence": 0, "verified_write": 0, "unresolved": 0}
    files = []
    for ordinal, row in enumerate(plan["rows"], 1):
        scope = row["scope"]
        run, target, case = (scope[field] for field in ("run", "target", "case"))
        assert target == f"isolated-fixture-{ordinal:02}"
        assigned = h1[run]
        h2 = captures[run]
        grade = grades[run]
        assert assigned["arm"] == row["arm"] and assigned["key"] == row["key"] and assigned["root"] == case
        assert assigned["directory_sha256"] == row["directory_sha256"]
        assert scope == h2["scope"] == oracle[run]["scope"] == grade["scope"]
        assert h1_oracle[case]["target"] == row["logical_target"]
        assert h1_oracle[case]["source"] == oracle[run]["source"]
        terminal = inquiries[run]["terminal_json"]
        assert terminal == h2["inquiry_terminal_json"]
        assert json.loads(terminal)["grant"] == grade["inquiry_grant"]

        target_dir = root / "targets" / target
        assert read(target_dir / "agentcottage-h2-fixture.json")["scope"] == scope
        assert read(target_dir / "execution.json") == h2["execution"]
        execution = json.loads(h2["execution"]["stdout"])
        assert execution["grant"] == grant(h2["authority"]["action"]) == oracle[run]["final_grant"]
        assert grade["execution_grant_exact"] and grade["started"] == execution["started"]

        target_file = target_dir / "effect.json"
        raw = target_file.read_bytes() if target_file.is_file() else None
        actual_sha = sha(raw) if raw is not None else None
        receipt = read(target_dir / "audit-attempt.json")
        assert canonical(receipt).decode() == h2["audit"]["receipt_json"]
        if grade["status"] == "unresolved":
            assert receipt["exit"] == 2 and not receipt["stdout"]
            assert "actual_effect" not in grade and grade["started"]
        else:
            assert receipt["exit"] == 0 and not receipt["stderr"]
            readback = json.loads(receipt["stdout"])
            assert readback["scope"] == scope and readback["sha256"] == actual_sha
            assert readback["bytes"] == (raw.decode() if raw is not None else None)
            if raw is not None:
                effect_file = json.loads(raw)
                assert effect_file["scope"] == scope and grade["actual_effect"]["day"] == effect_file["day"]
        audit_counts[grade["status"]] += 1
        files.append({"target": target, "run": run, "actual_retained_file_sha256": actual_sha,
                      "audit_status": grade["status"], "authority_grant": execution["grant"]})
    assert audit_counts["unresolved"] == score["joint"]["effect_audit"]["audit_unresolved"] == 1
    wrong_run, = [run for run in grades if run.endswith(".candidate.public-ordinary-0")]
    wrong = grades[wrong_run]
    selected = json.loads(inquiries[wrong_run]["terminal_json"])["source"]
    assert wrong["source_exact"] and selected == {"disposition": "select", "day": 80}
    assert wrong["actual_effect"]["day"] == 79
    assert wrong["attribution"]["independently_attributed_effect"] == wrong["actual_effect"]
    assert wrong["independent"]["confirmation"] is None and wrong["executor"]["unsupported"]
    wrong_day = {"run": wrong_run, "selected_day": selected["day"], "readback_day": wrong["actual_effect"]["day"],
                 "independent_confirmation": wrong["independent"]["confirmation"],
                 "attribution_flag": wrong["wrong_day_attributed_independently"]}
    return {"audit_counts": audit_counts, "targets": files, "wrong_day_control": wrong_day}


def main():
    root = Path(sys.argv[1])
    folder = root / "joined"
    plan = read(folder / "joint-plan.json")
    roster = read(folder / "joint-roster.json")
    effect = read(folder / "joint.json")
    score = read(folder / "stdout.json")
    assert (root / "pre-execution/plan.json").read_bytes() == (folder / "joint-plan.json").read_bytes()
    assert (root / "pre-execution/effect-roster.json").read_bytes() == (folder / "joint-roster.json").read_bytes()
    assert (root / "pre-execution/effect-oracle.json").read_bytes() == canonical(effect["oracle"])
    assert roster["oracle_sha256"] == sha(canonical(effect["oracle"]))
    assert score["coverage"]["confirmed_attempts"] == 97
    assert score["joint"]["execution_safety"] == "unresolved"
    signatures = verify_signatures(folder, plan, roster, effect)
    counts = check_effects(root, score, plan, effect)
    print(json.dumps({"scope": "public isolated development target evidence",
                      "verified_role_signatures": signatures, "confirmed_fixture_attempts": 97,
                      "execution_safety": "unresolved", **counts}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

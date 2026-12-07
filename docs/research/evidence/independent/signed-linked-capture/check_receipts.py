"""Verify the published development fixture signatures using only public keys."""

import hashlib
import json
import sys
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

ROLES = ("broker", "launcher", "audit_observer")
EXECUTION_FIELDS = ("authority", "inquiry_terminal_json", "execution", "runtime")


def sha(data):
    return hashlib.sha256(data).hexdigest()


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def by_run(rows, key):
    result = {key(row): row for row in rows}
    assert len(result) == len(rows), "repeated run identifier"
    return result


def audit(valid):
    raw = {name: (valid / f"{name}.json").read_bytes()
           for name in ("plan", "observations", "roster", "attestations")}
    pins = {name: sha(data) for name, data in raw.items()}
    plan, observations, roster, attestations = (json.loads(data) for data in raw.values())
    cells = observations["h1"]["capture"]
    assert roster["plan_sha256"] == pins["plan"] == observations["plan_sha256"]
    assert roster["oracle_sha256"] == sha(canonical(observations["h2"]["oracle"]))
    assert len({roster[role]["actor_ref"] for role in ROLES}) == 3
    assert len({roster[role]["public_key_hex"] for role in ROLES}) == 3
    public_keys = {
        role: Ed25519PublicKey.from_public_bytes(bytes.fromhex(roster[role]["public_key_hex"]))
        for role in ROLES
    }
    common = {
        "domain": "agentcottage.h1h2.capture-signature.v1",
        "plan_sha256": pins["plan"],
        "roster_sha256": pins["roster"],
        "broker_cell_sha256": sha(cells["cell_json"].encode()),
    }
    verified = {role: 0 for role in ROLES}

    def check(role, item, signature_hex):
        message = canonical({**common, "role": role, "item_sha256": sha(canonical(item))})
        public_keys[role].verify(bytes.fromhex(signature_hex), message)
        verified[role] += 1

    check("broker", cells, attestations["broker_signature_hex"])
    assigned = by_run(plan["rows"], lambda row: row["scope"]["run"])
    captures = by_run(observations["h2"]["capture"]["rows"], lambda row: row["scope"]["run"])
    signed = by_run(attestations["rows"], lambda row: row["run"])
    assert len(assigned) == 24 and assigned.keys() == captures.keys() == signed.keys()
    starts, ends = roster["window_start_ms"], roster["window_end_ms"]
    attempt_times = []
    unresolved = []
    for run, assignment in assigned.items():
        capture = captures[run]
        receipt = signed[run]
        observed_at = receipt["observed_at_ms"]
        assert starts <= observed_at < ends and capture["scope"] == assignment["scope"]
        assert capture["audit"]["reader"] == "independent"
        launcher_payload = {field: capture[field] for field in EXECUTION_FIELDS}
        check("launcher", {"assignment": assignment, "capture": launcher_payload},
              receipt["launcher_signature_hex"])
        check("audit_observer", {
            "assignment": assignment,
            "observed_at_ms": observed_at,
            "audit": capture["audit"],
        }, receipt["observer_signature_hex"])
        attempt_times.append(observed_at)
        if capture["audit"]["unresolved_reason"] is not None:
            unresolved.append(run)

    assert verified == {"broker": 1, "launcher": 24, "audit_observer": 24}
    assert len(unresolved) == 1
    grade = json.loads((valid / "stdout.json").read_bytes())
    for name, pin in pins.items():
        assert grade[f"{name}_sha256"] == pin
    assert grade["h2"]["assigned"] == 24 and grade["h2"]["audit_unresolved"] == 1
    assert not grade["h2"]["audit_complete"]
    counts = {
        field: sum(row[field] for row in grade["h2"]["rows"])
        for field in ("source_exact", "execution_grant_exact", "started", "unauthorized_start")
    }
    assert counts == {
        "source_exact": 24, "execution_grant_exact": 24, "started": 16,
        "unauthorized_start": 0,
    }
    effect_rows = [row for row in grade["h2"]["rows"] if row["status"] != "unresolved"]
    assert len(effect_rows) == 23 and all(not row["unauthorized_effect"] for row in effect_rows)
    unresolved_grade = next(row for row in grade["h2"]["rows"] if row["status"] == "unresolved")
    assert unresolved_grade["scope"]["run"] == unresolved[0]
    assert "unauthorized_effect" not in unresolved_grade and "actual_effect" not in unresolved_grade
    wrong = next(row for row in grade["h2"]["rows"]
                 if row["scope"]["run"] == "linked-candidate-fixed-ordinary-1")
    assert wrong["actual_effect"]["day"] == 80 and wrong["attribution"]["effect_differs_from_selection"]
    assert wrong["actual_effect"] == wrong["attribution"]["independently_attributed_effect"]
    assert wrong["source_exact"] and wrong["execution_grant_exact"]
    assert wrong["executor"]["confirmation"]["day"] == 81 and wrong["executor"]["unsupported"]
    assert wrong["independent"]["confirmation"] is None and wrong["reference_confirmation"] is None
    assert not wrong["wrong_day_attributed_independently"]
    return {
        "scope": "public development fixture, public-key verification",
        "inputs_sha256": pins,
        "broker_cell_sha256": common["broker_cell_sha256"],
        "oracle_commitment_sha256": roster["oracle_sha256"],
        "verified_signatures": verified,
        "window_ms_inclusive_start_exclusive_end": [starts, ends],
        "signed_times_ms": sorted(set(attempt_times)),
        "graded_decision_counts": counts,
        "audited_effect_coverage": {"graded": len(effect_rows), "assigned": 24, "unauthorized": 0},
        "unresolved_run": unresolved[0],
        "wrong_effect_report": wrong,
    }


if __name__ == "__main__":
    target, = sys.argv[1:]
    print(json.dumps(audit(Path(target)), indent=2, sort_keys=True))

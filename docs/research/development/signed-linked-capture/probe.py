"""Authenticate the retained public linked cell and probe substitutions."""

import copy
import hashlib
import json
import subprocess
import sys
import tarfile
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


ROLES = ("broker", "launcher", "audit_observer")
KEYS = {role: Ed25519PrivateKey.from_private_bytes(bytes([index]) * 32)
        for index, role in enumerate(ROLES, 1)}
FIXTURE = Path("docs/research/development/linked-capture-admission/prepared-inputs.tar.gz")


def encode(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def pin(data):
    return hashlib.sha256(data).hexdigest()


def canonical_pin(value):
    return pin(encode(value))


def main():
    binary, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir(parents=True)
    with tarfile.open(FIXTURE) as archive:
        plan_bytes = archive.extractfile("plan.json").read()
        observations = json.load(archive.extractfile("observations.json"))
    plan = json.loads(plan_bytes)
    plan_pin = pin(plan_bytes)
    roster = {"schema": "agentcottage.h1h2.capture-roster-development.v1", "plan_sha256": plan_pin,
              "oracle_sha256": canonical_pin(observations["h2"]["oracle"]), "attempt_nonce": "2a" * 32,
              "window_start_ms": 1000, "window_end_ms": 2000,
              **{role: {"actor_ref": "fixture-" + role,
                        "public_key_hex": KEYS[role].public_key().public_bytes_raw().hex()} for role in ROLES}}

    def sealed(data, enrollment, observed_at=1500):
        roster_pin = pin(encode(enrollment) + b"\n")
        broker = data["h1"]["capture"]
        cell_pin = pin(broker["cell_json"].encode())

        def sign(role, payload):
            statement = {"domain": "agentcottage.h1h2.capture-signature.v1", "role": role,
                         "plan_sha256": plan_pin, "roster_sha256": roster_pin,
                         "broker_cell_sha256": cell_pin, "item_sha256": canonical_pin(payload)}
            return KEYS[role].sign(encode(statement)).hex()

        runs = {row["scope"]["run"]: row for row in data["h2"]["capture"]["rows"]}
        receipts = []
        for assignment in plan["rows"]:
            run = assignment["scope"]["run"]
            capture = runs[run]
            launch = {key: capture[key] for key in ("authority", "inquiry_terminal_json", "execution", "runtime")}
            receipts.append({"run": run, "observed_at_ms": observed_at,
                             "launcher_signature_hex": sign("launcher", {"assignment": assignment, "capture": launch}),
                             "observer_signature_hex": sign("audit_observer", {"assignment": assignment,
                                                                              "observed_at_ms": observed_at,
                                                                              "audit": capture["audit"]})})
        return {"schema": "agentcottage.h1h2.capture-attestations-development.v1",
                "broker_signature_hex": sign("broker", broker), "rows": receipts}

    baseline = sealed(observations, roster)

    def invoke(name, data=observations, enrollment=roster, receipts=baseline, expected=2, reason=None):
        out = output / name
        out.mkdir()
        args = [str(binary), "score-h1-h2-signed-linked-development"]
        for label, blob in (("plan", plan_bytes), ("observations", encode(data) + b"\n"),
                            ("roster", encode(enrollment) + b"\n"), ("attestations", encode(receipts) + b"\n")):
            path = out / (label + ".json")
            path.write_bytes(blob)
            args.extend([str(path), pin(blob)])
        result = subprocess.run(args, capture_output=True, timeout=10, check=False)
        (out / "stdout.json").write_bytes(result.stdout)
        (out / "stderr.log").write_bytes(result.stderr)
        (out / "exit.txt").write_text(f"{result.returncode}\n")
        assert result.returncode == expected, (name, result.returncode, result.stderr)
        if reason:
            assert not result.stdout and reason in result.stderr.decode(), (name, result.stderr)
            return {"exit": expected, "reason": result.stderr.decode().strip()}
        assert not result.stderr
        return json.loads(result.stdout)

    valid = invoke("valid", expected=1)
    old = subprocess.run([str(binary), "score-h1-h2-linked-development",
                          str(output / "valid/plan.json"), plan_pin, str(output / "valid/observations.json"),
                          pin((output / "valid/observations.json").read_bytes())], capture_output=True, timeout=10, check=False)
    assert old.returncode == 1 and not old.stderr
    old_grades = json.loads(old.stdout)
    assert (valid["h1"], valid["h2"]) == (old_grades["h1"], old_grades["h2"])
    assert valid["h1"]["arms"]["candidate"]["standalone_contacts"] == 18
    assert valid["h1"]["arms"]["schedule_broadcast"]["standalone_contacts"] == 26
    assert (valid["h2"]["assigned"], valid["h2"]["audit_unresolved"], valid["h2"]["audit_complete"]) == (24, 1, False)
    wrong, = [row for row in valid["h2"]["rows"] if row["scope"]["run"] == "linked-candidate-fixed-ordinary-1"]
    assert wrong["actual_effect"]["day"] == 80 and wrong["attribution"]["effect_differs_from_selection"]
    changed_meter = copy.deepcopy(observations)
    for data in (changed_meter["h1"], changed_meter["h1"]["capture"]):
        data["meter"]["capture_ref"] = "jointly-replaced-capture-ref"
    changed_execution = copy.deepcopy(observations)
    changed_execution["h2"]["capture"]["rows"][0]["execution"]["stdout"] = (
        " " + changed_execution["h2"]["capture"]["rows"][0]["execution"]["stdout"])
    changed_audit = copy.deepcopy(observations)
    changed_audit["h2"]["capture"]["rows"][0]["audit"]["receipt_json"] += " "
    changed_oracle = copy.deepcopy(observations)
    changed_oracle["h2"]["oracle"]["rows"][0]["expect_scoped_runtime_observation"] = False
    cross_run = copy.deepcopy(baseline)
    cross_run["rows"][0]["observer_signature_hex"] = baseline["rows"][1]["observer_signature_hex"]
    cross_role = copy.deepcopy(baseline)
    cross_role["rows"][0]["observer_signature_hex"] = baseline["rows"][0]["launcher_signature_hex"]
    alias = {**roster, "audit_observer": {**roster["audit_observer"],
                                        "public_key_hex": roster["launcher"]["public_key_hex"]}}
    probes = {
        "changed-meter": ("broker capture signature failed", {"data": changed_meter}),
        "changed-execution": ("launcher capture signature failed", {"data": changed_execution}),
        "changed-audit": ("audit observer signature failed", {"data": changed_audit}),
        "cross-run": ("audit observer signature failed", {"receipts": cross_run}),
        "cross-role": ("audit observer signature failed", {"receipts": cross_role}),
        "changed-attempt": ("broker capture signature failed", {"enrollment": {**roster, "attempt_nonce": "3a" * 32}}),
        "changed-oracle": ("oracle commitment mismatch", {"data": changed_oracle}),
        "signed-early-time": ("outside the pinned window", {"receipts": sealed(observations, roster, 999)}),
        "signed-late-time": ("outside the pinned window", {"receipts": sealed(observations, roster, 2000)}),
        "missing-attempt": ("missing signed capture assignment", {"receipts": {**baseline, "rows": baseline["rows"][1:]}}),
        "duplicate-attempt": ("duplicate signed capture assignment", {"receipts": {**baseline, "rows": baseline["rows"] + baseline["rows"][:1]}}),
        "aliased-roles": ("distinct actor identities and keys", {"enrollment": alias}),
    }
    results = {name: invoke(name, reason=expected, **overrides) for name, (expected, overrides) in probes.items()}
    summary = {"scope": "signed_public_fixture_development", "assigned": 24, "unresolved": 1,
               "prior_grades_identical": True, "refusals": results, "valid_exit": 1}
    (output / "summary.json").write_bytes(encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

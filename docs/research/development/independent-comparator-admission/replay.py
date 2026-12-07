"""Join synthetic signed comparator declarations without implementing a comparator."""

from copy import deepcopy
import importlib.util
import json
from pathlib import Path
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

DEV = Path("docs/research/development")
spec = importlib.util.spec_from_file_location("cold_start_fixture", DEV / "h1-cold-start-admission/replay.py")
cold = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cold)
composed, fixtures = cold.composed, cold.fixtures
encode, digest, pin = fixtures.encode, fixtures.digest, fixtures.pin
COMMAND = "score-h1-h2-crossed-comparator-startup-development"
DOMAIN = "agentcottage.h1h2.crossed-comparator-startup-capture-signature.v1"
ROW_DOMAIN = "agentcottage.h1.comparator-startup-signature.v1"


def declarations(data):
    source = json.loads(data["source"])
    cost = json.loads(data["cost"])
    keys = {role: Ed25519PrivateKey.from_private_bytes(bytes([seed]) * 32)
            for seed, role in enumerate(("candidate_owner", "operator", "launch_observer"), 141)}
    roles = {role: {"actor_ref": f"synthetic-declaration-{role}",
                    "public_key_hex": key.public_key().public_bytes_raw().hex()}
             for role, key in keys.items()}
    # Commitments label declaration-only fixtures. No policy is supplied or executed here.
    freeze = {"policy_sha256": digest(b"synthetic comparator artifact commitment"),
              "adapter_sha256": digest(b"synthetic comparator adapter commitment"),
              "roster_sha256": pin(roles)}
    assigned = {row["run"]: row for row in cost["assignments"]}
    pinned = {}
    for row in source["processes"]:
        assignment = assigned[row["run"]]
        if assignment["arm"] == "candidate":
            pinned[assignment["root"]] = json.loads(row["startup_json"])["directory_json"]
    rows = []
    for row in source["processes"]:
        assignment = assigned[row["run"]]
        if assignment["arm"] == "independent_comparator":
            root = assignment["root"]
            directory = pinned[root]
            assert digest(directory.encode()) == assignment["directory_sha256"]
            rows.append({"startup": {
                "run": assignment["run"], "profile": assignment["key"], "case_id": root,
                "directory_json": directory,
                "policy_sha256": freeze["policy_sha256"], "adapter_sha256": freeze["adapter_sha256"],
                "source_terminal_sha256": digest(row["terminal_json"].encode()),
                "isolation": "proof_free_directory_and_broker_only",
            }})
    return {"schema": "agentcottage.h1.comparator-startup-observations-development.v1",
            "roles": roles, "rows": rows}, freeze, keys, pinned


def sign_rows(observations, freeze, keys, data):
    assert pin(observations["roles"]) == freeze["roster_sha256"]
    for row in observations["rows"]:
        for prefix, role in (("operator", "comparator_operator"),
                             ("launch_observer", "comparator_launch_observer")):
            row[prefix + "_signature_hex"] = fixtures.sign(
                keys[prefix], role, row["startup"], ROW_DOMAIN,
                digest(data["plan"]), freeze["roster_sha256"], digest(data["source"]),
            )


def main():
    binary, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    data, inventory, original, effects = cold.archive_input(cold.COLD, "proof-replayed")
    base, freeze, keys, directories = declarations(data)
    sign_rows(base, freeze, keys, data)

    def invoke(name, observations=base, commitments=freeze, raw=data, audited=effects, *,
               domain=DOMAIN, replace=False):
        plan = {"schema": "agentcottage.h1h2.crossed-comparator-startup-development-plan.v1",
                "witness_trust_sha256": original["witness_trust_sha256"],
                "conditioned": original["conditioned"], "freeze": commitments,
                "comparator_capture_sha256": pin(observations)}
        signed = cold.seal(plan, audited, composed.runtime_pins(raw), domain)
        result = composed.invoke(binary, output / name, COMMAND,
                                 {**raw, "inventory": inventory, **signed,
                                  "comparator-startup": b"{}" if replace else encode(observations)})
        if replace or domain != DOMAIN:
            expected = b"comparator capture pin" if replace else b"signature"
            assert result.returncode == 2 and not result.stdout and expected in result.stderr
            return
        report = composed.report(result)
        assert report["coverage"]["confirmed_attempts"] == 98
        assert report["joint"]["assigned"] == 48
        assert report["report"]["primary_inconclusive"] == 99
        assert not composed.completed_cell(report)["compared"]
        return report

    accepted = invoke("signed-fixture-declarations")
    assert accepted["cold_start"]["attested_comparator_startups"] == 12
    assert accepted["cold_start"]["observed_proof_free_startups"] == 14
    audit = accepted["comparator"]["audit"]
    assert len(audit["admitted_runs"]) == audit["assigned"] == 12 and not audit["issues"]

    def check(report, reason, admitted=11, *, joint=accepted["joint"]):
        audit = report["comparator"]["audit"]
        assert len(audit["admitted_runs"]) == admitted
        assert audit["assigned"] == 12
        assert {issue["reason"] for issue in audit["issues"]} == {reason}
        assert report["joint"] == joint

    missing = deepcopy(base)
    missing["rows"].pop()
    check(invoke("missing-row", missing), "missing_startup")

    foreign = deepcopy(base)
    first = foreign["rows"][0]["startup"]
    first["directory_json"] = next(literal for root, literal in directories.items() if root != first["case_id"])
    sign_rows(foreign, freeze, keys, data)
    check(invoke("wrong-directory", foreign), "assignment_or_directory_mismatch")

    terminal = deepcopy(base)
    terminal["rows"][0]["startup"]["source_terminal_sha256"] = "ab" * 32
    sign_rows(terminal, freeze, keys, data)
    check(invoke("wrong-originating-terminal", terminal), "source_terminal_mismatch")

    artifacts = {**freeze, "policy_sha256": "bc" * 32}
    check(invoke("changed-frozen-policy", commitments=artifacts), "executable_commitment_mismatch", 0)

    aliased = deepcopy(base)
    aliased["roles"]["launch_observer"] = json.loads(data["source-scope"])["observer"]
    aliased_scope = {**freeze, "roster_sha256": pin(aliased["roles"])}
    aliased_keys = {**keys, "launch_observer": fixtures.source.KEY}
    sign_rows(aliased, aliased_scope, aliased_keys, data)
    alias_result = invoke("aliased-source-observer", aliased, aliased_scope)
    assert "distinct actor identities and keys" in alias_result["comparator"]["issue"]
    assert "attested_comparator_startups" not in alias_result["cold_start"]
    assert alias_result["joint"] == accepted["joint"]

    substituted = deepcopy(base)
    row = substituted["rows"][0]
    row["operator_signature_hex"], row["launch_observer_signature_hex"] = (
        row["launch_observer_signature_hex"], row["operator_signature_hex"])
    check(invoke("swapped-role-signatures", substituted), "signature_mismatch")

    warm_data = {name: json.loads(raw) for name, raw in data.items()}
    warm = deepcopy(base)
    marker = warm["rows"][0]["startup"]
    process = next(row for row in warm_data["source"]["processes"] if row["run"] == marker["run"])
    payload = json.loads(process["terminal_json"])
    payload["preloaded_checks"] = []
    process["terminal_json"] = encode(payload).decode() + "\n"
    fixture = deepcopy(effects)
    effect_row = next(row for row in fixture["capture"]["rows"] if row["scope"]["run"] == marker["run"])
    effect_row["inquiry_terminal_json"] = process["terminal_json"]
    fixtures.sign_process(warm_data)
    warm_raw = {name: encode(value) for name, value in warm_data.items()}
    marker["source_terminal_sha256"] = digest(process["terminal_json"].encode())
    sign_rows(warm, freeze, keys, warm_raw)
    result = invoke("conflicting-preloaded-terminal", warm, raw=warm_raw, audited=fixture)
    check(result, "preload_interface_conflict")
    assert "preload_interface" in {row["boundary"] for row in result["cold_start"]["runs"]}

    invoke("foreign-pinned-capture", replace=True)
    invoke("previous-effect-domain", domain=cold.DOMAIN)
    summary = {"attested_synthetic_comparator_rows": 12, "observed_supported_starts": 14,
               "primary_comparisons_admitted": 0, "retained_attempts": 98, "retained_effect_rows": 48,
               "row_failure_controls": 5, "alias_control": 1, "integrity_refusals": 2}
    (output / "summary.json").write_bytes(encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

"""Reconcile the disclosed declarations and test binding to literal source-capture bytes."""

from collections import Counter
from copy import deepcopy
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import shlex
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


SOURCE = Path("docs/research/development/independent-comparator-admission/replay.py")


def digest(raw):
    return sha256(raw).hexdigest()


def canonical(data):
    return json.dumps(data, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def load(folder, name):
    return json.loads((folder / f"{name}.json").read_bytes())


def boundaries(report):
    return dict(Counter(run["boundary"] for run in report["cold_start"]["runs"]))


def by_arm(report):
    counts = {}
    for run in report["cold_start"]["runs"]:
        counts.setdefault(run["arm"], Counter())[run["boundary"]] += 1
    return {arm: dict(tally) for arm, tally in counts.items()}


def verify_declarations(raw, plan, observation):
    assert plan["comparator_capture_sha256"] == digest(canonical(observation))
    freeze = plan["freeze"]
    roles = observation["roles"]
    assert len({item["actor_ref"] for item in roles.values()}) == len(roles) == 3
    assert len({item["public_key_hex"] for item in roles.values()}) == 3
    assert digest(canonical(roles)) == freeze["roster_sha256"]
    assignments = {row["run"]: row for row in json.loads(raw["cost"])["assignments"]
                   if row["arm"] == "independent_comparator"}
    processes = {row["run"]: row for row in json.loads(raw["source"])["processes"]}
    rows = {row["startup"]["run"]: row for row in observation["rows"]}
    assert len(rows) == len(observation["rows"]) == len(assignments) == 12
    assert rows.keys() == assignments.keys()
    for run, row in rows.items():
        submitted = row["startup"]
        assigned = assignments[run]
        assert assigned["key"] == submitted["profile"] and assigned["root"] == submitted["case_id"]
        assert digest(submitted["directory_json"].encode()) == assigned["directory_sha256"]
        assert json.loads(submitted["directory_json"])["id"] == assigned["root"]
        assert digest(processes[run]["terminal_json"].encode()) == submitted["source_terminal_sha256"]
        assert submitted["policy_sha256"] == freeze["policy_sha256"]
        assert submitted["adapter_sha256"] == freeze["adapter_sha256"]
        assert submitted["isolation"] == "proof_free_directory_and_broker_only"
        for field in ("operator", "launch_observer"):
            statement = {"domain": "agentcottage.h1.comparator-startup-signature.v1", "role": "comparator_" + field,
                         "plan_sha256": digest(raw["plan"]), "roster_sha256": freeze["roster_sha256"],
                         "broker_cell_sha256": digest(raw["source"]), "item_sha256": digest(canonical(submitted))}
            key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(roles[field]["public_key_hex"]))
            key.verify(bytes.fromhex(row[field + "_signature_hex"]), canonical(statement))
    return sorted(rows)


def main():
    binary, comparator_replay, cold_replay, output = (Path(arg).resolve() for arg in sys.argv[1:])
    spec = importlib.util.spec_from_file_location("comparator_fixture", SOURCE)
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    cold = fixture.cold
    baseline = comparator_replay / "signed-fixture-declarations"
    raw, inventory, _, original_effects = cold.archive_input(cold.COLD, "proof-replayed")
    for name, contents in raw.items():
        assert contents == (baseline / f"{name}.json").read_bytes()
    plan = load(baseline, "joint-plan")
    original = load(baseline, "comparator-startup")
    runs = verify_declarations(raw, plan, original)
    posed, freeze, keys, _ = fixture.declarations(raw)
    fixture.sign_rows(posed, freeze, keys, raw)
    assert posed == original and freeze == plan["freeze"]
    original_report = load(baseline, "stdout")
    assert original_report["comparator"]["audit"]["admitted_runs"] == runs
    assert boundaries(original_report) == {"attested_comparator": 12, "observed_frozen": 2,
                                            "observed_pinned": 12, "opaque_startup": 22}
    assert by_arm(original_report) == {"candidate": {"observed_pinned": 12},
                                       "frozen_r21": {"observed_frozen": 1, "opaque_startup": 11},
                                       "schedule_broadcast": {"observed_frozen": 1, "opaque_startup": 11},
                                       "independent_comparator": {"attested_comparator": 12}}
    broker = json.loads(raw["broker"])
    signers = [item["signer"] for item in broker["endpoints"]]
    for role_file in ("roster", "scope", "source-scope", "broker", "joint-roster"):
        signers.extend(value for value in load(baseline, role_file).values()
                       if isinstance(value, dict) and "public_key_hex" in value)
    for field in ("actor_ref", "public_key_hex"):
        assert {role[field] for role in original["roles"].values()}.isdisjoint(signer[field] for signer in signers)
    cold_names = ("observed-cold", "changed-trust-pin", "preloaded-excluded", "preloaded-marker-removed")
    cold_reports = {name: load(cold_replay / name, "stdout") for name in cold_names}
    assert boundaries(cold_reports["observed-cold"]) == {"observed_frozen": 2, "observed_pinned": 12,
                                                        "opaque_startup": 34}
    assert cold_reports["changed-trust-pin"]["joint"] == cold_reports["observed-cold"]["joint"]
    warm = cold_reports["preloaded-excluded"]
    assert boundaries(warm) == {"observed_frozen": 1, "opaque_startup": 23, "preload_interface": 24}
    assert cold_reports["preloaded-marker-removed"]["joint"] == warm["joint"]

    changed = {**raw, "source": raw["source"] + b"\n"}
    assert json.loads(changed["source"]) == json.loads(raw["source"])
    assert digest(changed["source"]) != digest(raw["source"])
    output.mkdir()

    def invoke(label, evidence):
        submitted = canonical(evidence)
        changed_plan = {**plan, "comparator_capture_sha256": digest(submitted)}
        sealed = cold.seal(changed_plan, original_effects, fixture.composed.runtime_pins(changed), fixture.DOMAIN)
        inputs = {**changed, "inventory": inventory, **sealed, "comparator-startup": submitted}
        path = output / label
        response = fixture.composed.invoke(binary, path, fixture.COMMAND, inputs)
        argv = [str(binary), fixture.COMMAND]
        for name, raw_input in inputs.items():
            argv.extend((str(path / f"{name}.json"), digest(raw_input)))
        (path / "command.txt").write_text(shlex.join(argv) + "\n")
        report = fixture.composed.report(response)
        assert report["joint"] == original_report["joint"]
        assert report["coverage"] == original_report["coverage"] and report["coverage"]["confirmed_attempts"] == 98
        assert report["cold_start"]["observed_proof_free_startups"] == 14
        assert report["report"]["primary_inconclusive"] == 99
        assert fixture.composed.completed_cell(report)["compared"] == []
        audit = report["comparator"]["audit"]
        return {"exit": response.returncode, "admitted_runs": audit["admitted_runs"], "issues": audit["issues"],
                "boundaries": boundaries(report), "stdout_sha256": digest(response.stdout),
                "joint_equal": True, "physical_coverage_equal": True,
                "input_sha256": {name: digest(raw_input) for name, raw_input in inputs.items()}}

    stale = invoke("original-signatures", original)
    assert not stale["admitted_runs"] and {issue["run"] for issue in stale["issues"]} == set(runs)
    assert {issue["reason"] for issue in stale["issues"]} == {"signature_mismatch"}
    rebound = deepcopy(original)
    fixture.sign_rows(rebound, freeze, keys, changed)
    assert [row["startup"] for row in original["rows"]] == [row["startup"] for row in rebound["rows"]]
    assert verify_declarations(changed, {**plan, "comparator_capture_sha256": digest(canonical(rebound))}, rebound) == runs
    recovered = invoke("resealed-signatures", rebound)
    assert recovered["admitted_runs"] == runs and not recovered["issues"]
    assert recovered["boundaries"] == boundaries(original_report)
    assert stale["input_sha256"]["comparator-startup"] == digest(canonical(original))

    summary = {"scope": "project_internal_disclosed_declaration_fixture", "verified_role_signatures": 24,
               "verified_resealed_role_signatures": 24,
               "prior_cold_boundary_counts": {name: boundaries(report) for name, report in cold_reports.items()},
               "comparator_boundary_counts": boundaries(original_report), "comparator_boundaries_by_arm": by_arm(original_report),
               "retained_attempts": 98,
               "retained_effect_rows": 48, "primary_inconclusive_profiles": 99,
               "original_source_capture_sha256": digest(raw["source"]), "changed_source_capture_sha256": digest(changed["source"]),
               "original_signatures": stale, "resealed_signatures": recovered}
    (output / "first.json").write_bytes(canonical(summary) + b"\n")
    print(f"Verified {len(runs)} declarations and 24 signatures. A one-byte source change withheld {len(stale['issues'])}; rebinding admitted {len(recovered['admitted_runs'])}.")


if __name__ == "__main__":
    main()

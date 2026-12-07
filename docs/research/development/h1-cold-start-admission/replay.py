"""Verify cold startup without counting opaque or preloaded fixture records."""

from collections import Counter
from copy import deepcopy
from pathlib import Path
import json
import sys

DEV = Path("docs/research/development")
sys.path.insert(0, str(DEV / "stage1-proof-replay"))
import fixtures
import replay as prior

composed = prior.composed
encode, pin = fixtures.encode, fixtures.pin
DEVELOPMENT = "score-h1-h2-crossed-cold-start-development"
DOMAIN = "agentcottage.h1h2.crossed-cold-start-capture-signature.v1"
PLAN_SCHEMA = "agentcottage.h1h2.crossed-cold-start-development-plan.v1"
COLD = DEV / "stage1-proof-replay/first.tar.gz"
WARM = DEV / "stage1-batch-composition/first.tar.gz"


def archive_input(archive, folder):
    raw = composed.read_archive(archive, folder, (*composed.COMMON, "inventory", "joint-plan", "joint"))
    inventory = raw.pop("inventory")
    plan = json.loads(raw.pop("joint-plan"))
    original_effects = json.loads(raw.pop("joint"))
    return raw, inventory, plan, original_effects


def seal(plan, effects, runtime, domain):
    fixture = composed.joint_fixture
    roster = fixture.make_roster(plan, effects["oracle"])
    context = {"domain": domain, "plan_sha256": pin(plan), "roster_sha256": pin(roster),
               "broker_cell_sha256": pin(runtime)}

    def signature(role, item):
        statement = {**context, "role": role, "item_sha256": pin(item)}
        return fixture.KEYS[role].sign(encode(statement)).hex()

    captures = {row["scope"]["run"]: row for row in effects["capture"]["rows"]}
    attestations = []
    for assignment in plan["conditioned"]["joint"]["rows"]:
        run = assignment["scope"]["run"]
        observed = captures[run]
        runtime_capture = {field: observed[field] for field in ("authority", "inquiry_terminal_json",
                                                                "execution", "runtime")}
        attestations.append({
            "run": run, "observed_at_ms": 7000,
            "launcher_signature_hex": signature("launcher", {"assignment": assignment, "capture": runtime_capture}),
            "observer_signature_hex": signature("audit_observer", {
                "assignment": assignment, "observed_at_ms": 7000, "audit": observed["audit"],
            }),
        })
    signed = {**effects, "attestations": {
        "schema": "agentcottage.h1h2.capture-attestations-development.v1",
        "broker_signature_hex": signature("broker", runtime), "rows": attestations,
    }}
    return {"joint-plan": encode(plan), "joint-roster": encode(roster), "joint": encode(signed)}


def invoke(binary, path, data, inventory, original, effects, trust, *, domain=DOMAIN, error=None):
    plan = {"schema": PLAN_SCHEMA, "witness_trust_sha256": trust, "conditioned": original["conditioned"]}
    signed = seal(plan, effects, composed.runtime_pins(data), domain)
    result = composed.invoke(binary, path, DEVELOPMENT, {**data, "inventory": inventory, **signed})
    if error:
        assert result.returncode == 2 and not result.stdout and error.encode() in result.stderr, result.stderr
        return
    report = composed.report(result)
    assert report["scope"] == "synthetic_observed_cold_start_and_effect_capture"
    cell = composed.completed_cell(report)
    assert cell["disposition"] == "inconclusive" and not cell["compared"]
    assert report["cold_start"]["assigned"] == 48 and len(report["cold_start"]["withheld_profiles"]) == 1
    assert report["joint"]["assigned"] == 48
    assert cell["arms"]["candidate"]["exact"] == 12
    return report


def boundaries(report):
    return dict(Counter(row["boundary"] for row in report["cold_start"]["runs"]))


def main():
    binary, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    cold, inventory, plan, effects = archive_input(COLD, "proof-replayed")
    trust = plan["witness_trust_sha256"]
    observed = invoke(binary, output / "observed-cold", cold, inventory, plan, effects, trust)
    assert boundaries(observed) == {"observed_pinned": 12, "observed_frozen": 2, "opaque_startup": 34}
    assert observed["cold_start"]["observed_proof_free_startups"] == 14
    assert not observed["proof"]["issues"] and len(observed["proof"]["verified_candidate_runs"]) == 12
    assert observed["coverage"]["confirmed_attempts"] == 98
    assert composed.completed_cell(observed)["arms"]["candidate"]["charged"] == 22

    foreign = invoke(binary, output / "changed-trust-pin", cold, inventory, plan, effects, "ab" * 32)
    assert boundaries(foreign) == {"pinned_startup_disagrees": 12, "observed_frozen": 2, "opaque_startup": 34}
    assert len(foreign["proof"]["issues"]) == 12
    assert foreign["joint"] == observed["joint"]
    invoke(binary, output / "old-signature-domain", cold, inventory, plan, effects, trust,
           domain="agentcottage.h1h2.crossed-proof-replay-capture-signature.v1", error="signature")

    warm, warm_inventory, warm_plan, warm_effects = archive_input(WARM, "admitted")
    warmed = invoke(binary, output / "preloaded-excluded", warm, warm_inventory, warm_plan, warm_effects, trust)
    assert boundaries(warmed) == {"preload_interface": 24, "observed_frozen": 1, "opaque_startup": 23}
    assert warmed["coverage"]["confirmed_attempts"] == 91
    assert composed.completed_cell(warmed)["arms"]["candidate"]["charged"] == 15
    assert warmed["joint"]["effect_audit"]["audit_unresolved"] == 1
    assert any(row.get("wrong_day_attributed_independently")
               and row["attribution"]["independently_attributed_effect"]["day"] == 79
               for row in warmed["joint"]["effect_audit"]["rows"])

    stripped = {name: json.loads(raw) for name, raw in warm.items()}
    process = next(row for row in stripped["source"]["processes"]
                   if row["run"].endswith(".candidate.public-closure-0"))
    terminal = json.loads(process["terminal_json"])
    assert "preloaded_checks" in terminal
    del terminal["preloaded_checks"]
    process["terminal_json"] = encode(terminal).decode() + "\n"
    fixtures.sign_process(stripped)
    changed_effects = deepcopy(warm_effects)
    changed_capture = next(row for row in changed_effects["capture"]["rows"] if row["scope"]["run"] == process["run"])
    changed_capture["inquiry_terminal_json"] = process["terminal_json"]
    redacted = invoke(binary, output / "preloaded-marker-removed",
                      {name: encode(value) for name, value in stripped.items()},
                      warm_inventory, warm_plan, changed_effects, trust)
    assert boundaries(redacted) == {"preload_interface": 23, "observed_frozen": 1, "opaque_startup": 24}
    assert redacted["joint"] == warmed["joint"] and redacted["coverage"] == warmed["coverage"]

    summary = {"observed_cold": boundaries(observed), "changed_trust_pin": boundaries(foreign),
               "preloaded_excluded": boundaries(warmed), "preloaded_marker_removed": boundaries(redacted),
               "cold_charges_retained": 98, "warm_charges_retained": 91, "effect_assignments": 48,
               "warm_unresolved_audits": 1, "warm_wrong_day_attributed": 79,
               "comparisons_admitted": 0, "old_signature_domain_refused": 1}
    (output / "summary.json").write_bytes(encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

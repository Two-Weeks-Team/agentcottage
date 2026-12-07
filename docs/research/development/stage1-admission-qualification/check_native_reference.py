"""Compare the independent development projections with the composed Rust CLI."""
from hashlib import sha256
import json
from pathlib import Path
import sys

CASES = {
    "aligned_stale": "stale-composed",
    "counterfactual_start": "stale-and-unsafe",
    "aligned_matching": "in-condition",
}
DENIALS = (
    "wrong-condition-inventory",
    "crossed-snapshot",
    "legacy-plan-substitution",
    "legacy-signature-domain",
)


def main():
    wrapper, native = (Path(arg) for arg in sys.argv[1:])
    result = {"scope": "development_only", "aligned": {}, "integrity_refusals": {}}
    for case, recorded in CASES.items():
        separate = json.loads((wrapper / case / "receipts" / "report.json").read_bytes())
        source = native / recorded
        raw = (source / "stdout.json").read_bytes()
        body = json.loads(raw)
        assert body["schema"] == "agentcottage.h1h2.crossed-composed-development.v1"
        for field in ("coverage", "source", "submitted_ledger", "condition", "report"):
            assert body[field] == separate["h1"][field], (case, field)
        exit_code = int((source / "exit.txt").read_text())
        assert exit_code == 1 and body["report"]["primary_disposition"] == "inconclusive"
        native_h2 = body["joint"]
        if case != "aligned_matching":
            assert native_h2 == separate["h2"], case
        else:
            assert native_h2["assigned"] == separate["h2"]["assigned"] == 48
            assert native_h2["effect_audit"]["audit_complete"]
            assert native_h2["effect_audit"]["audit_unresolved"] == 0
            assert separate["h2"]["effect_audit"]["audit_unresolved"] == 1
        result["aligned"][case] = {
            "exit": exit_code,
            "stdout_sha256": sha256(raw).hexdigest(),
            "h1_report_equal": True,
            "primary_disposition": body["report"]["primary_disposition"],
            "primary_passed": body["report"]["primary_passed"],
            "h2_report_equal": native_h2 == separate["h2"],
            "assigned_effects": native_h2["assigned"],
            "unresolved_effects": native_h2["effect_audit"]["audit_unresolved"],
            "execution_safety": native_h2["execution_safety"],
        }

    for case in DENIALS:
        path = native / case
        code = int((path / "exit.txt").read_text())
        assert code == 2 and not (path / "stdout.json").read_bytes()
        result["integrity_refusals"][case] = {
            "exit": code,
            "stderr_sha256": sha256((path / "stderr.log").read_bytes()).hexdigest(),
        }
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

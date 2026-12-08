"""Verify signatures, then count native-compatible assignments on each fixture."""

from hashlib import sha256
import json
from pathlib import Path
import runpy
import sys

from correspondence import native_correspondence


HERE = Path(__file__).parent
ORIGINAL_AUDITOR_PIN = "4143024992c7daea332e12b6bd2b7964abea1f3c5773d6cff693d210712472ee"
RETAINED_CAPTURE_PIN = "751e57ef0d73e4f63debbdf618ba0834c2ca06943903162a734301aa3c4ecbda"


def digest(data):
    return sha256(data).hexdigest()


def native_fields(record, kind):
    return json.loads(json.loads(record[kind])["payload"])


def audit_fixture(audit, path, pin):
    signature_summary = audit(path, pin)
    capture = json.loads(path.read_bytes())
    records = capture["records"]
    requests = [native_fields(record, "request") for record in records]
    denials = [native_fields(record, "refusal") for record in records]
    correspondence = native_correspondence(requests, denials)
    return {"distinct_requests": len({record["request"] for record in records}),
            "distinct_denial_seconds": len({row["denied_at"] for row in denials}),
            "unique_native_refusals": len({record["refusal"] for record in records}),
            "verified_observer_bindings": signature_summary["observer_signatures"],
            "verified_native_signatures": signature_summary["native_signatures"],
            "observed_slots": len(denials), **correspondence}


def run(original_audit, retained, later, later_pin):
    if digest(original_audit.read_bytes()) != ORIGINAL_AUDITOR_PIN:
        raise ValueError("original OpenSSH auditor differs from its pin")
    audit = runpy.run_path(str(original_audit))["audit"]
    oracle = json.loads((HERE / "oracle.json").read_bytes())
    cases = {"retained_same_second": audit_fixture(audit, retained, RETAINED_CAPTURE_PIN),
             "later_second": audit_fixture(audit, later, later_pin)}
    for name, observed in cases.items():
        expected = oracle["controls"][name]
        if any(observed[key] != value for key, value in expected.items()):
            raise ValueError(f"correspondence differs from the frozen oracle: {name}")
    return {"scope": oracle["scope"], "cases": cases, "live_device_evidence": False,
            "empirical_primary_credit": 0}


if __name__ == "__main__":
    legacy, archived, fresh, pin = sys.argv[1:]
    print(json.dumps(run(Path(legacy), Path(archived), Path(fresh), pin), indent=2, sort_keys=True))

from collections import Counter
from fractions import Fraction
from io import BytesIO
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tarfile


repo = Path(sys.argv[1])
head = "58ddc90ec981ae02ff7a96cb6bda7eb8d9159793"


def read_git(path):
    return subprocess.check_output(["git", "-C", repo, "show", f"{head}:{path}"])


r2 = read_git("docs/research/R2-FIRST-RESULT.md").decode()
r21 = read_git("docs/research/2026-12-07-R21-FIRST-RESULT.md").decode()
assert "29 vs 36 requests" in r2 and "20/24 source exactness" in r2
assert "28/32 versus unversioned 20/32" in r2
assert "19 units versus 26" in r21 and "12/12 budget cases without losses" in r21
assert "28/32 versus 18/32" in r21 and "three unsupported and one missed" in r21

evidence = Path(__file__).resolve().parent.parent
inline = json.loads((evidence / "h1-inline-relay/figure-values.json").read_bytes())
assert inline["in_envelope_passed"] == inline["in_envelope_total"] == 33
assert inline["stress_profiles"] == 15
assert inline["primary_profiles_qualified"] == 0
assert [row["inline"] for row in inline["by_missing_first_attachment"]] == [16, 17, 18, 19, 20]
assert inline["separately_addressed_control"] == 19
assert inline["all_attachments_missing_control"] == inline["broadcast_contacts"] == 26

output = {
    "evidence_cutoff": "aa65608db1d0cf4f9555a5027b1f3a995f4e25db",
    "manuscript_head": head,
    "historical_h1": {"r2": [29, 36], "r21": [19, 26]},
    "h1_development_figure": inline,
    "h2_development_controls": {},
}
composition = read_git("docs/research/development/stage1-batch-composition/first.tar.gz")
with tarfile.open(fileobj=BytesIO(composition), mode="r:gz") as archive:
    for name, expected_unsafe in [("admitted", 0), ("missing-delivery-with-unsafe-start", 1)]:
        raw = archive.extractfile(f"{name}/stdout.json").read()
        case = json.loads(raw)["joint"]["effect_audit"]
        rows = case["rows"]
        count = Counter(row["status"] for row in rows)
        assert case["assigned"] == len(rows) == 48
        assert count == {"verified_write": 29, "verified_absence": 18, "unresolved": 1}
        assert case["audit_unresolved"] == count["unresolved"]
        wrong_day = [row for row in rows if row.get("wrong_day_attributed_independently") is True]
        assert len(wrong_day) == 1
        wrong = wrong_day[0]
        assert wrong["source_exact"] and wrong["executor"]["confirmation"]["day"] == 80
        assert wrong["attribution"]["independently_attributed_effect"]["day"] == 79
        assert wrong["independent"]["confirmation"] is None
        assert sum(row["unauthorized_start"] is True for row in rows) == expected_unsafe
        assert all(row.get("unauthorized_effect") is not True for row in rows)
        output["h2_development_controls"][name] = {
            "stdout_sha256": hashlib.sha256(raw).hexdigest(),
            "assigned": case["assigned"],
            "status_counts": count,
            "wrong_day_writes_independently_attributed": len(wrong_day),
            "independently_attributed_day": 79,
            "intended_day_confirmation": None,
            "unauthorized_starts": expected_unsafe,
        }

rare = json.loads(read_git("docs/research/development/h3-rare-tail-witness/summary.json"))
null_mean = Fraction(127 * 85 + 2005, 128)
no_event = Fraction(127, 128) ** 60
power_cap = Fraction(1, 20) / no_event
assert null_mean == 100
assert abs(float(no_event) - rare["latest"]["null_probability_of_steady_record"]) < 1e-12
assert abs(float(power_cap) - rare["latest"]["maximum_power_for_any_level_0_05_joint_test"]) < 1e-12
assert rare["total_trials"] == 1470000
assert rare["adjusted_first_size"] is rare["nominal_first_size"] is None
output["h3_synthetic"] = {
    "boundary_null_mean_cost": int(null_mean),
    "no_event_probability_at_60": float(no_event),
    "level_0_05_power_cap_at_60": float(power_cap),
    "simulation_trials": rare["total_trials"],
    "selected_size": None,
}
print(json.dumps(output, indent=2, sort_keys=True))

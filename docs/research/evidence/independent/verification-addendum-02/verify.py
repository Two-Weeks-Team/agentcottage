from hashlib import sha256
import json
from pathlib import Path
import re
from subprocess import check_output


PACKAGE = Path(__file__).resolve().parent
ROOT = PACKAGE.parents[4]
RESEARCH = ROOT / "docs/research"
EVIDENCE = RESEARCH / "evidence/independent"
ADDENDUM = RESEARCH / "manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-02.md"


def read(path):
    return json.loads(path.read_bytes())


def verify_git_blob(pin, check_checkout=True):
    archived = check_output(["git", "-C", ROOT, "show", f"{pin['head']}:{pin['locator']}"])
    assert sha256(archived).hexdigest() == pin["sha256"], pin["locator"]
    if check_checkout:
        assert archived == (ROOT / pin["locator"]).read_bytes(), pin["locator"]


pins = read(PACKAGE / "source-pins.json")
for pin in pins:
    verify_git_blob(pin)

links = re.findall(r"\]\(([^)]+)\)", ADDENDUM.read_text())
assert all((ADDENDUM.parent / locator.split("#", 1)[0]).is_file() for locator in links)
r2 = (RESEARCH / "R2-FIRST-RESULT.md").read_text()
r21 = (RESEARCH / "2026-12-07-R21-FIRST-RESULT.md").read_text()
assert "29 vs 36" in r2 and "four false-closure source losses" in r2
assert all(value in r21 for value in ("12/12 budget cases", "19 units versus 26", "28/32 versus 18/32", "zero errors versus four"))
stage1 = read(EVIDENCE / "release-preflights" / "first.json")["stage1"]
assert stage1["primary_outcomes"] == {"admitted": 0, "inconclusive": 99}

parity = read(EVIDENCE / "h1-cross-archive-input-parity" / "first.json")
counts = parity["counts"]
assert counts["profiles_with_matching_complete_ordinary_input"] == 50
assert counts["modern_broadcast_root_comparisons"] == 600 and counts["modern_broadcast_contacts"] == 1300
assert counts["modern_candidate_contact_prefixes"] == 908
assert parity["frozen_selective_broadcast_input_check"]["roots"] == 204 and parity["primary_comparisons_admitted"] == 0
traffic = read(RESEARCH / "development/h1-field-cost-bounds/evidence/first.json")
assert traffic["observed_field_assignments"] == 0 and traffic["finite_cells"] == 1296
traffic_cases = {case["case"]: case["traffic"] for case in traffic["literal"]}
assert traffic_cases["uncertain_preparation"] == "inconclusive" and traffic_cases["adverse_known_charges"] == "misses"

h2 = read(EVIDENCE / "h2-confirmation-input-parity" / "first.json")
assert h2["primary_study_results"] == 0 and [case["assigned"] for case in h2["cases"]] == [192] * 4
matched = h2["cases"][1]
assert matched["case"] == "shared_wrong_claim" and matched["runtime_present"] == [True, True]
assert matched["schedule_record_errors"] == matched["executor_record_errors"] == {"independent": 0, "executor": 1}
missing = h2["cases"][3]
assert missing["case"] == "shared_wrong_claim_one_missing_runtime" and missing["runtime_present"] == [True, False]
assert missing["executor_record_errors"] == {"independent": 1, "executor": 1}
assert missing["current_gates"]["independent_confirmation"] == "passed"

clock = read(EVIDENCE / "m2-clock-preflight" / "first.json")
assert clock["clock_offset_interval_ns"] == [-490202000, 1956733000] and not clock["actual_start_or_effect_verified"]
admission = read(EVIDENCE / "experiment-readiness" / "field-admission-recheck.json")
assert admission["pilot"]["pilot"]["head"] == clock["reported_checkout_head"]
assert admission["inventory"]["pilot"][0]["attachedAgents"] == 0
h3 = read(EVIDENCE / "h3-rare-tail-witness" / "first.json")
assert {case["n"]: round(case["power_cap"] * 100, 2) for case in h3["rows"] if case["n"] in (12, 60)} == {12: 5.49, 60: 8.00}
assert round(h3["ideal_six_triple_no_spike"] * 100, 2) == 95.40
assert h3["adjusted_first_size"] is None and h3["nominal_first_size"] is None
assert sha256((EVIDENCE / "h3-rare-tail-witness" / "h3-rare-tail.png").read_bytes()).hexdigest() == h3["figure"]["png_sha256"]

image_pins = []
for prefix in ("h2-confirmation-parity", "m2-clock-preflight"):
    image_pins.extend(read(EVIDENCE / f"image-manifest.{prefix}.json")["sources"])
for pin in image_pins:
    verify_git_blob(pin, check_checkout=False)

print(json.dumps({"scope": "internal source checks for working addendum 02",
                  "document_sha256": sha256(ADDENDUM.read_bytes()).hexdigest(),
                  "exact_source_pins_verified": len(pins),
                  "relative_links_checked": len(links),
                  "manifest_image_source_pins_verified": len(image_pins),
                  "new_empirical_endpoints_admitted": 0}, indent=2, sort_keys=True))

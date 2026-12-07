from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess


root = Path(__file__).resolve().parents[5]
research = root / "docs/research"
evidence = research / "evidence/independent"
paper = research / "manuscript/INDEPENDENT-VERIFICATION-ADDENDUM.md"
sources = []


def load(path):
    path = evidence / path
    sources.append(path)
    return json.loads(path.read_bytes())


def json_lines(path, case):
    path = evidence / path
    sources.append(path)
    return next(cell for cell in map(json.loads, path.read_text().splitlines()) if cell["case"] == case)


document = paper.read_text()
links = re.findall(r"\]\(([^)]+)\)", document)
for locator in links:
    assert (paper.parent / locator.split("#", 1)[0]).is_file(), locator

release = load("release-preflights/first.json")
stage1 = release["stage1"]
assert stage1["release_tests"] == 80 and stage1["confirmed_attempts"] == 98
assert stage1["effect_assignments"] == 48 and stage1["attested_comparator_fixture_rows"] == 12
assert stage1["primary_outcomes"] == {"admitted": 0, "inconclusive": 99}
launch = load("stage1-frozen-baseline-startup/first.json")
assert (launch["reproduced_frozen"], launch["reproduced_schedule"], len(launch["missing_registry"])) == (9, 12, 3)

availability = load("r21-registry-availability/summary.json")["profiles"]
by_mask = {row["mask"]: row for row in availability if row["missing_registry_outcome"] == "timeout"}
assert len(by_mask) == 16
assert [by_mask[mask]["frozen_r21"] for mask in (0, 5, 6, 9, 10, 15)] == [16, 23, 23, 23, 23, 30]
assert all(row["schedule_broadcast"] == 26 and row["source_exact_per_arm"] == 12 for row in availability)
assert [row["mask"] for row in availability if row["under_30_percent_reduction_cap"]] == [0]
assert next(row for row in availability if row["missing_registry_outcome"] == "empty")["frozen_r21"] == 23
figure = load("image-manifest.r21-registry-availability.json")
for pin in figure["sources"]:
    artifact = subprocess.check_output(["git", "-C", root, "show", f"{pin['head']}:{pin['locator']}"])
    assert sha256(artifact).hexdigest() == pin["sha256"]
    assert artifact == (root / pin["locator"]).read_bytes()

inline = load("h1-inline-relay/figure-values.json")
assert inline["in_envelope_passed"] == inline["in_envelope_total"] == 33
assert inline["separately_addressed_control"] == 19 and inline["all_attachments_missing_control"] == 26
assert release["m2"]["release_tests"] == 22
held = json_lines("m2-expiring-request/first.jsonl", "expiry_after_issuance")
assert held["state"] == "held" and held["target_effect_count"] == 0 and held["original_bytes_recovered"]
reserved = json_lines("m2-expiring-request/first.jsonl", "expiry_during_writer_wait")
assert reserved["state_after_expiry"] == "reserved" and not reserved["recoverable_after_expiry"]
denial = json_lines("m2-expiring-request/first.jsonl", "revocation_denial_scope")
assert denial["prepared_digest_signed"] and not denial["request_digest_signed"]
sequence = json_lines("m2-request-path-gate/first.jsonl", "request_required_sequence")
assert sequence["local_effects"] == 1 and sequence["observer_settled"] and sequence["successor_pair_recovered"]

h3 = load("h3-blinded-evaluation/first.json")
assert h3["literal_queue_byte_variants"] == 6 and h3["normalized_visible_content_variants"] == 1
assert h3["same_pin_changed_outcome_exit"] == 2 and h3["repinned_changed_outcome_accepted"]
followup = evidence / "h3-blinded-evaluation/WORDING-FOLLOWUP.md"
assert "34 unsubmitted, one submitted awaiting return and one joined" in followup.read_text()
sources.append(followup)
coordinator = load("experiment-readiness/coordinator-response.json")
assert coordinator["state"] == "done" and coordinator["confirmed_new_operating_authorization_references"] == 0
readiness = load("experiment-readiness/four-role-followup.json")
assert readiness["m2_wiring_and_roles_pending"] and not readiness["real_endpoints_admitted"]

print(json.dumps({"scope": "internal addendum verification of disclosed development evidence",
                  "relative_links_checked": len(links), "r21_figure_artifact_pins_verified": len(figure["sources"]),
                  "document_sha256": sha256(paper.read_bytes()).hexdigest(),
                  "source_sha256": {str(path.relative_to(root)): sha256(path.read_bytes()).hexdigest()
                                    for path in sources},
                  "new_empirical_endpoint_count": 0}, indent=2, sort_keys=True))

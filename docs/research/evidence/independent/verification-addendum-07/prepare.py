"""Stage the exact seventh addendum packet for the established deterministic packer."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
from posixpath import normpath
import re
import runpy
import subprocess
import sys


BASE = "docs/research/evidence/independent"
DEV = "docs/research/development"
LANE = f"{BASE}/verification-addendum-07"
PAPER = "docs/research/manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-07.md"
PRIOR_HELPER = f"{BASE}/verification-addendum-05/prepare.py"


def claims(entries):
    def read(path):
        return json.loads(entries[path])

    kit = read(f"{DEV}/stage1-operator-startup-kit/first.json")
    receipt = read(f"{DEV}/stage1-operator-startup-kit/packet.json")
    assert (kit["released_root_frames"], kit["literal_startups_matched"], kit["eligible_schedule_routes"]) == (12, 168, 26)
    assert (receipt["payload_checksums"], receipt["stand_in_replays"], receipt["stand_in_fixture_contacts"]) == (13, 1, 3)
    assert kit["independent_comparator_credit"] == receipt["candidate_or_comparator_scores_created"] == 0

    h1 = read(f"{DEV}/h1-registry-timing-evidence/first.json")
    assert h1["counts"] == {"delivered": 3, "inconsistent": 4, "timeout": 3, "unresolved": 6}
    assert len(h1["cases"]) == h1["verified_fixture_contacts"] == 16
    assert all(row["charged_contacts"] == 1 and row["matches_frozen_oracle"] for row in h1["cases"])
    assert Counter(row["projected_kind"] for row in h1["cases"]) == {None: 13, "claim": 2, "explicit_empty": 1}
    prior_h1 = read(f"{DEV}/h1-registry-deadline/first.json")
    assert all((row["charges"]["candidate"], row["charges"]["frozen_schedule_broadcast"]) == (18, 26) for row in prior_h1["cases"].values())

    h2 = read(f"{DEV}/h2-effect-lineage/first.json")
    assert h2["assigned_count"] == 8 and all(row["source_day"] == 81 for row in h2["cases"])
    assert Counter(row["disposition"] for row in h2["cases"]) == {"verified_write": 3, "verified_no_assigned_write": 2, "unresolved": 3}
    same_reads = h2["cases"][:3]
    for field in ("initial_read", "final_read"):
        assert len({row["available_evidence"][field]["sha256"] for row in same_reads}) == 1
    assert [row["observed_assigned_days"] for row in same_reads] == [[], [81], [80]]
    assert sum(row["confirmation"] == "confirmed" for row in h2["cases"]) == 1
    stale = next(row for row in h2["cases"] if row["id"] == "stale_write_missing_final")
    assert stale["observed_unauthorized_writes"] == 1 and stale["available_evidence"]["final_read"] is None

    h3 = read(f"{DEV}/h3-cross-cohort/first.json")
    assert Counter(row["disposition"] for row in h3["cases"].values()) == {"disjoint_fixture": 1, "known_repeat": 4, "unresolved": 3}
    for row in h3["cases"].values():
        assert row["pilot_assigned"] == {"blocks": 6, "episodes": 18, "slots": 18}
        assert row["confirmation_assigned"] == {"blocks": 12, "episodes": 36, "slots": 36}
    assert h3["confirmed_enrollment_floor"] is None
    assert read(f"{DEV}/h3-draw-provenance/summary.json")["complete"]["numerical_only_adjusted"] == 13

    m2 = read(f"{DEV}/m2-offline-close/first.json")
    assert Counter(row["disposition"] for row in m2["cases"].values()) == {"qualified_fixture": 3, "await_reconciliation": 12, "halt_committed_start": 1}
    held = m2["cases"]["committed_with_pending_terminal"]
    assert held["terminal"] == "unresolved" and re.fullmatch(r"[0-9a-f]{64}", held["retained_committed_start_sha256"])
    assert m2["starts_issued"] == m2["live_device_observations"] == 0
    assert all(source["empirical_primary_credit"] == 0 for source in (kit, h1, h2, m2)) and h3["empirical_episodes_admitted"] == 0

    earlier = read(f"{BASE}/operating-admission-refresh/metadata.json")
    stage1 = read(f"{BASE}/stage1-operator-handoff/ADMISSION-RESPONSE.json")
    paired = read(f"{BASE}/m2-offline-close-review/ADMISSION-RESPONSE.json")
    assert earlier["coordinator_checked_utc"] == "2026-12-08T04:08:23Z" and earlier["operating_authorization_references_verified"] == 0
    assert stage1["checked_utc"] == "2026-12-08T04:52:18Z" and stage1["stage1_new_operating_references_verified"] == 0
    assert paired["checked_utc"] == "2026-12-08T05:16:10Z" and paired["paired_m2_new_operating_references_verified"] == 0
    references = read(f"{BASE}/stage1-operator-handoff/ref-check.json")
    assert references["repository"]["private"] is True
    assert "d54d8a9736b106cf8db53d9ca88387e7996ff225\trefs/heads/ComBba/agentcottage-stage1-methods-v0.11" in references["git_ref_rows"]

    verdicts = read(f"{BASE}/verification-addendum-05/verdicts.json")
    assert verdicts["H1"]["historical_R2_combined_gate"] == verdicts["H1"]["historical_R21_combined_gate"] == "rejected"
    assert verdicts["H2"]["historical_R2_fixture_comparison"] == verdicts["H2"]["historical_R21_fixture_comparison"] == "supported"
    assert all(verdicts[key]["working_prospective_verdict"] == "inconclusive" for key in ("H1", "H2", "H3"))
    assert verdicts["M2"]["paired_one_effect_and_successor"] == verdicts["external_review"] == "open"


def archive_member(path, spec, digest):
    raw = path.read_bytes()
    assert path.name == spec["name"] and digest(raw) == spec["sha256"]
    return raw


def stage(repo, head, predecessor, operator, output):
    helper_path = repo / PRIOR_HELPER
    assert sha256(helper_path.read_bytes()).hexdigest() == "8b6a38c6d7285168fbabc523776c5e91af551b90580c1cc48ea6d75fefab1775"
    helpers = runpy.run_path(str(helper_path))
    blob, digest, encode = (helpers[identifier] for identifier in ("blob", "digest", "encode"))
    selected = json.loads(blob(repo, head, f"{LANE}/selection.json"))
    cutoff = selected["technical_evidence_cutoff"]
    subprocess.run(["git", "-C", str(repo), "merge-base", "--is-ancestor", cutoff, head], check=True, timeout=5)
    locators = {path: cutoff for path in selected["technical_paths"]} | {PAPER: head}
    assert len(locators) == len(selected["technical_paths"]) + 1
    entries = {path: blob(repo, locators[path], path) for path in locators}
    links = re.findall(r"\]\(([^)]+)\)", entries[PAPER].decode())
    for href in links:
        target = normpath(str(PurePosixPath(PAPER).parent / href.partition("#")[0]))
        assert "://" not in href and target in entries, href

    figure_pins = []
    for locator, scope in selected["figure_manifests"].items():
        figure = json.loads(entries[locator])
        assert all(row["status"] == "verified" and row["scope"] == scope for row in figure["entries"])
        for source in figure["sources"]:
            path = source["locator"]
            assert source["locator_type"] == "repository"
            assert digest(blob(repo, source["head"], path)) == digest(entries[path]) == source["sha256"]
            figure_pins.append(source)
    history = json.loads(entries[f"{BASE}/verification-addendum-05/selection.json"])["preserved_history"]
    for source in history:
        assert digest(blob(repo, source["head"], source["locator"])) == source["sha256"]
    claims(entries)

    files = {f"supplement/{path}": raw for path, raw in entries.items()}
    for path, identifier in ((predecessor, "previous_archive"), (operator, "operator_archive")):
        files[path.name] = archive_member(path, selected[identifier], digest)
    catalogue = {"scope": "local private working addendum review", "draft_head": head, "technical_evidence_cutoff": cutoff,
                 "previous_archive": selected["previous_archive"], "operator_archive": selected["operator_archive"],
                 "exact_supplement_files": [dict(head=locators[path], locator=path, member=f"supplement/{path}",
                                                 sha256=digest(raw), bytes=len(raw)) for path, raw in sorted(entries.items())],
                 "figure_source_pins": figure_pins, "historical_source_pins": history, "relative_links_verified": len(links),
                 "protected_originals_included": 0, "empirical_endpoints_added": 0, "external_review": "open"}
    files["catalogue.json"] = encode(catalogue)
    files["README.md"] = ("# AgentCottage local addendum 07 review packet\n\n"
                          f"[Working addendum 07](supplement/{PAPER}) links its direct evidence. "
                          "The prior private packet and separate disclosed operator startup archive retain their original digests. "
                          "The operator archive contains only the startup subset. This enclosing record is for private technical review. "
                          "Check the extracted files with `shasum -a 256 -c SHA256SUMS`.\n").encode()
    files["SHA256SUMS"] = "".join(f"{digest(raw)}  {path}\n" for path, raw in sorted(files.items())).encode()
    output.mkdir()
    for name, data in files.items():
        destination = output / name
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(data)
    return {"draft_head": head, "exact_files": len(entries), "figure_source_pins": len(figure_pins),
            "historical_source_pins": len(history), "relative_links_verified": len(links),
            "protected_originals_included": 0, "empirical_endpoints_added": 0}


if __name__ == "__main__":
    repo, head, predecessor, operator, output = sys.argv[1:]
    print(json.dumps(stage(Path(repo), head, Path(predecessor), Path(operator), Path(output)), indent=2, sort_keys=True))

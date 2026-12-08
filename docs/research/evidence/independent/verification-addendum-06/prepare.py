"""Stage exact addendum sources for the existing deterministic review packer."""

from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
from posixpath import normpath
import re
import runpy
import sys


BASE = "docs/research/evidence/independent"
LANE = f"{BASE}/verification-addendum-06"
PREDECESSOR = f"{BASE}/verification-addendum-05"
PAPER = "docs/research/manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-06.md"
DEV = "docs/research/development"


def claims(entries):
    def read(path):
        return json.loads(entries[path])

    h1 = read(f"{DEV}/h1-registry-deadline/first.json")
    m2 = read(f"{DEV}/m2-refusal-order-audit/first.json")
    h3 = read(f"{DEV}/h3-blind-chronology/first.json")
    readiness = read(f"{BASE}/operating-admission-refresh/metadata.json")
    verdicts = read(f"{PREDECESSOR}/verdicts.json")
    assert h1["fixture"]["root_count"] == 12 and h1["fixture"]["first_loss_mask"] == 5
    assert h1["fixture"]["witness_omission"] == 1 and h1["fixture"]["cutoff"] == 100
    assert not h1["independently_operated_comparator_observed"] and h1["charged_preparation_in_fixture"] == 0
    for name, selective, missing in (("all_before", 16, 0), ("three_at", 19, 1), ("four_after", 20, 1),
                                     ("balanced_late", 23, 2), ("all_late", 30, 4)):
        row = h1["cases"][name]
        assert row["charges"] == {"candidate": 18, "frozen_schedule_broadcast": 26, "frozen_r21": selective}
        assert row["verified_source_and_grant_per_arm"] == 12 and row["candidate_meets_broadcast_threshold"]
        assert row["candidate_minus_frozen_selective"] == 18 - selective
        assert sum(r["charged_registry_attempts"] for r in row["registry"].values()) == 4
        assert sum(r["disposition"] == "timeout" for r in row["registry"].values()) == missing
        assert all(r["projected_claim"] == (r["arrival"] < 100) for r in row["registry"].values())
    assert sum(row["matched_prior_files"] or 0 for row in h1["cases"].values()) == 288

    for name, unique in (("retained_same_second", 1), ("later_second", 2)):
        row = m2["cases"][name]
        assert row["observed_slots"] == 2 and row["unique_native_refusals"] == unique
        assert row["compatible_edges"] == 4 and row["compatible_bijections"] == 2 and row["verified_observer_bindings"] == 2
    assert not m2["live_device_evidence"]

    original = h3["original"]
    assert (original["assigned_episodes"], original["assigned_slots"], original["joined_evaluations"],
            original["pending_evaluations"], original["unsubmitted_slots"], original["unresolved_critical_incidents"]) == (18, 36, 1, 1, 34, 1)
    assert sorted(row["chronology"] for row in h3["cases"].values()) == ["failed"] * 4 + ["inconclusive"] * 3 + ["qualified_fixture"]
    mixed = h3["cases"]["early_unblind_missing_close"]
    assert mixed["failed"] == ["assessment_before_unblind"] and mixed["unresolved"] == ["enrollment_close_before_unblind"]
    assert h1["empirical_primary_credit"] == m2["empirical_primary_credit"] == h3["empirical_episodes_admitted"] == 0

    assert readiness["operating_authorization_references_verified"] == 0
    assert readiness["coordinator_checked_utc"] == "2026-12-08T04:08:23Z"
    assert readiness["git_refs"] == {"refs/heads/main": "1460755873575c1ef73734065f27cad6402078ad",
                                     "refs/heads/ComBba/agentcottage-stage1-methods-v0.11": "d54d8a9736b106cf8db53d9ca88387e7996ff225"}
    assert all(verdicts[key]["working_prospective_verdict"] == "inconclusive" for key in ("H1", "H2", "H3"))
    assert verdicts["M2"]["paired_one_effect_and_successor"] == verdicts["external_review"] == "open"


def stage(repo, head, prior_path, output):
    helpers_path = repo / PREDECESSOR / "prepare.py"
    assert sha256(helpers_path.read_bytes()).hexdigest() == "8b6a38c6d7285168fbabc523776c5e91af551b90580c1cc48ea6d75fefab1775"
    helpers = runpy.run_path(str(helpers_path))
    blob, digest, encode = (helpers[name] for name in ("blob", "digest", "encode"))
    selection = json.loads(blob(repo, head, f"{LANE}/selection.json"))
    previous = prior_path.read_bytes()
    assert prior_path.name == selection["previous_archive"] and digest(previous) == selection["previous_sha256"]
    entries = {path: blob(repo, head, path) for path in selection["paths"]}
    assert len(entries) == len(selection["paths"])
    links = re.findall(r"\]\(([^)]+)\)", entries[PAPER].decode())
    parent = PurePosixPath(PAPER).parent
    for href in links:
        assert "://" not in href and normpath(str(parent / href.partition("#")[0])) in entries, href

    sources = []
    for locator in selection["figure_manifests"]:
        manifest = json.loads(entries[locator])
        assert all(row["status"] == "verified" and row["scope"] == "development_fixture_observation"
                   for row in manifest["entries"])
        for item in manifest["sources"]:
            path = item["locator"]
            assert item["locator_type"] == "repository"
            assert digest(blob(repo, item["head"], path)) == digest(entries[path]) == item["sha256"]
            sources.append(item)
    history = json.loads(entries[f"{PREDECESSOR}/selection.json"])["preserved_history"]
    for item in history:
        assert digest(blob(repo, item["head"], item["locator"])) == item["sha256"]
    claims(entries)

    files = {f"supplement/{path}": data for path, data in entries.items()}
    catalogue = {"scope": "local private working addendum review", "draft_head": head,
                 "technical_evidence_cutoff": selection["technical_evidence_cutoff"],
                 "previous_archive": prior_path.name, "previous_sha256": digest(previous),
                 "exact_supplement_files": [{"head": head, "locator": path, "member": f"supplement/{path}",
                                             "sha256": digest(data), "bytes": len(data)} for path, data in sorted(entries.items())],
                 "figure_source_pins": sources, "historical_source_pins": history, "relative_links_verified": len(links),
                 "protected_originals_included": 0, "empirical_endpoints_added": 0, "external_review": "open"}
    files[prior_path.name] = previous
    files["catalogue.json"] = encode(catalogue)
    files["README.md"] = ("# AgentCottage local addendum 06 review packet\n\n"
                          f"[Working addendum 06](supplement/{PAPER}) links its direct evidence. "
                          "The previous private packet is embedded at its original digest. "
                          "Check the extracted files with `shasum -a 256 -c SHA256SUMS`.\n").encode()
    files["SHA256SUMS"] = "".join(f"{digest(data)}  {path}\n" for path, data in sorted(files.items())).encode()
    output.mkdir()
    for name, data in files.items():
        target = output / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    return {"draft_head": head, "exact_files": len(entries), "figure_source_pins": len(sources),
            "historical_source_pins": len(history), "relative_links_verified": len(links),
            "protected_originals_included": 0, "empirical_endpoints_added": 0}


if __name__ == "__main__":
    repo, head, previous, destination = sys.argv[1:]
    print(json.dumps(stage(Path(repo), head, Path(previous), Path(destination)), indent=2, sort_keys=True))

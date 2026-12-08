"""Assemble the exact eighth addendum packet for the deterministic local packer."""

from fractions import Fraction
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
from posixpath import normpath
import re
import runpy
import subprocess
import sys

from jsonschema import Draft202012Validator, FormatChecker


BASE = "docs/research/evidence/independent"
DEV = "docs/research/development"
LANE = f"{BASE}/verification-addendum-08"
PAPER = "docs/research/manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-08.md"
PRIOR_HELPER = f"{BASE}/verification-addendum-05/prepare.py"
PACKER = f"{BASE}/stage1-shared-development-broker/pack.py"


def claims(entries):
    def report(name, file="first.json"):
        result = json.loads(entries[f"{DEV}/{name}/{file}"])
        assert result["observed_field_assignments"] == result["empirical_primary_credit"] == 0
        return result

    frame = report("h1-field-shared-cost")
    cases = frame["cases"]
    favorable, adverse, unresolved = (cases[name] for name in ("eight_known", "ten_known", "two_missing_slots"))
    assert [(row["candidate"], row["broadcast"], row["decision"]) for row in (favorable, adverse, unresolved)] == [
        ([72, 72], [104, 104], "meets"), ([74, 74], [104, 104], "misses"), ([72, 74], [104, 104], "inconclusive")]
    assert [Fraction(row["point_savings"]) for row in (favorable, adverse)] == [Fraction(4, 13), Fraction(15, 52)]
    assert frame["heterogeneous"]["omitting_overhead_on_ten_known"] == "5/13"
    assert frame["heterogeneous"]["charging_whole_overhead_per_sampled_cluster_on_eight_known"] == "1/13"

    partition = "h1-field-charge-partition"
    first_partition = report(partition)["cases"]
    roster = report(partition, "inventory.json")["cases"]
    support = report(partition, "support.json")["cases"]
    assert sum(map(len, (first_partition, roster, support))) == 21
    assert first_partition["same_endpoint_retry"]["physical_charges"] == 51
    assert first_partition["shared_once"]["physical_charges"] == 50
    assert all(row["traffic"] == "unverified_partition" for row in roster.values())
    assert support["candidate_omission_and_grant_violation"]["decision"] == "misses"
    assert support["broadcast_expansion_and_source_loss"]["source"] == "loss"
    assert support["mutually_consistent_identity_substitution"]["decision"] == "meets"

    observer = "h1-observer-cost-join"
    observer_cases = report(observer)["cases"]
    original, alternate = (observer_cases[name] for name in ("recorded_capture", "alternative_empty_under_own_pin"))
    assert (original["confirmed_attempts"], original["cancelled_before_send"], original["candidate"],
            original["broadcast"], original["savings"]) == (96, 1, 18, 26, "4/13")
    assert (alternate["confirmed_attempts"], alternate["candidate"], alternate["broadcast"]) == (94, 16, 26)
    assert observer_cases["both_relabel_nonce"]["candidate"] is None
    assert observer_cases["both_omit_registry"]["confirmed_attempts"] == 96
    assert report(observer, "malformed.json")["cases"]["missing_nonce_with_source_and_grant_failure"]["grant"] == "violation"
    pending = report(observer, "pending.json")["case"]
    assert pending["confirmed_attempts"] == 96 and pending["candidate"] is None and "pending_boundary" in pending["issues"]
    streams = json.loads(entries[f"{DEV}/{observer}/closure-comparison.json"])
    assert all(streams["common_files"].values()) and streams["same_launch_assignments"]
    registry = streams["channels"]["registry"]
    assert (registry["closed_count_recorded"], registry["closed_count_conditional_alternate"]) == (3, 0)
    assert all(registry[key] for key in ("common_open_window", "common_stop_window", "common_stop_ref"))

    checkpoint = "h1-observation-checkpoint"
    first_check = report(checkpoint)["cases"]
    audit_check = report(checkpoint, "audit.json")["cases"]
    assert len(first_check) + len(audit_check) == 18
    for name in ("later_conflict_keeps_first_replay", "validly_signed_rewrite"):
        row = first_check[name]
        assert row["first_candidate"] == 18 and row["current_candidate"] is None
    assert first_check["two_distinct_before_score"]["current_candidate"] is None
    assert audit_check["retrospective_without_current_history"]["first_candidate"] == 18
    assert audit_check["retrospective_without_current_history"]["current_candidate"] is None
    quiet = json.loads(entries[f"{DEV}/{checkpoint}/quiet-history.json"])
    assert quiet["current_bytes_equal_first"] and quiet["current_candidate"] == 18 and not quiet["proves_fresh_acquisition"]

    read_gate = "h1-current-history-read"
    reads = report(read_gate)["cases"]
    authorization = report(read_gate, "authorization.json")["cases"]
    structure = report(read_gate, "authority-structure.json")["cases"]
    assert sum(map(len, (reads, authorization, structure))) == 23
    assert reads["fresh_quiet_read"]["current_candidate"] == reads["misreporting_reader_signs_stale_prefix"]["current_candidate"] == 18
    assert reads["same_read_replayed_in_new_audit"]["current_candidate"] is None
    assert reads["fresh_read_reports_an_actual_fixture_conflict"]["read_verified"]
    assert reads["fresh_read_reports_an_actual_fixture_conflict"]["current_candidate"] is None
    bad = structure["contradictory_duplicate_reader_role_with_known_failures"]
    assert (bad["confirmed"], bad["first_candidate"], bad["current_candidate"], bad["source"], bad["grant"], bad["decision"]) == (
        96, 18, None, "loss", "violation", "misses")
    recheck = json.loads(entries[f"{BASE}/{read_gate}-review/OPERATING-REFERENCE-RECHECK.json"])
    assert recheck["checked_utc"] == "2026-12-08T06:32:22Z"
    assert set(recheck["new_usable_references_verified"].values()) == {0}
    assert recheck["independence_scope"] == "project_internal"

    verdicts = json.loads(entries[f"{BASE}/verification-addendum-05/verdicts.json"])
    assert verdicts["H1"]["historical_R2_combined_gate"] == verdicts["H1"]["historical_R21_combined_gate"] == "rejected"
    assert verdicts["H2"]["historical_R2_fixture_comparison"] == verdicts["H2"]["historical_R21_fixture_comparison"] == "supported"
    assert all(verdicts[key]["working_prospective_verdict"] == "inconclusive" for key in ("H1", "H2", "H3"))
    assert verdicts["M2"]["paired_one_effect_and_successor"] == verdicts["external_review"] == "open"
    return {
        "scope": "disclosed_synthetic_and_historical_separately_scored",
        "empirical_endpoints_added": 0, "verdicts": verdicts,
        "representative_fixture_costs": [favorable, adverse, unresolved],
        "partition_controls": 21, "checkpoint_controls": 18, "read_controls": 23,
        "original_observer_candidate_broadcast": [18, 26], "alternate_observer_candidate_broadcast": [16, 26],
        "current_read_authority_stale_counterexample": reads["misreporting_reader_signs_stale_prefix"],
        "operating_reference_check": recheck,
    }


def stage(repo, manuscript_head, previous, output):
    assert re.fullmatch(r"[0-9a-f]{40}", manuscript_head)
    selection_bytes = subprocess.check_output(
        ["git", "-C", str(repo), "cat-file", "blob", f"{manuscript_head}:{LANE}/selection.json"], timeout=5
    )
    selected = json.loads(selection_bytes)
    assert set(selected["helpers"]) == {PRIOR_HELPER, PACKER}
    helper = repo / PRIOR_HELPER
    assert sha256(helper.read_bytes()).hexdigest() == selected["helpers"][PRIOR_HELPER]
    helpers = runpy.run_path(str(helper))
    blob, digest, encode = (helpers[key] for key in ("blob", "digest", "encode"))
    cutoff = selected["technical_evidence_cutoff"]
    for locator, pin in selected["helpers"].items():
        assert digest((repo / locator).read_bytes()) == digest(blob(repo, cutoff, locator)) == pin
    subprocess.run(["git", "-C", str(repo), "merge-base", "--is-ancestor", cutoff, manuscript_head], check=True, timeout=5)
    predecessor = selected["previous_archive"]
    previous_bytes = previous.read_bytes()
    assert previous.name == predecessor["name"] and digest(previous_bytes) == predecessor["sha256"]

    entries, metadata = {}, {}

    def add(head, locator, member):
        raw = blob(repo, head, locator)
        if member in entries:
            assert entries[member] == raw, member
        else:
            entries[member] = raw
            metadata[member] = {"head": head, "locator": locator, "member": member, "sha256": digest(raw), "bytes": len(raw)}
        return raw

    technical_paths = selected["technical_paths"]
    assert len(technical_paths) == len(set(technical_paths))
    allowed_sources = set(technical_paths) | set(selected["additional_allowed_figure_paths"])
    flat = {path: add(cutoff, path, f"supplement/{path}") for path in technical_paths}
    for name in (PAPER, f"{LANE}/prepare.py", f"{LANE}/replay.sh", f"{LANE}/selection.json"):
        flat[name] = add(manuscript_head, name, f"supplement/{name}")

    links = re.findall(r"][(]([^)]+)[)]", flat[PAPER].decode())
    for href in links:
        target = normpath(str(PurePosixPath(PAPER).parent / href.partition("#")[0]))
        assert "://" not in href and target in flat, href
    schema = json.loads(flat[f"{BASE}/image-manifest.schema.json"])
    validator = Draft202012Validator(schema, format_checker=FormatChecker())
    figure_pins = []
    for locator, scope in selected["figure_manifests"].items():
        figure = json.loads(flat[locator])
        validator.validate(figure)
        assert all(row["scope"] == scope and row["status"] == "verified"
                   and row["verification"]["independence_scope"] == "project_internal" for row in figure["entries"]), locator
        for source in figure["sources"]:
            path = source["locator"]
            assert source["locator_type"] == "repository" and path in allowed_sources
            raw = blob(repo, source["head"], path)
            assert digest(raw) == source["sha256"]
            member = f"supplement/{path}"
            if path in flat and flat[path] != raw:
                member = f"versioned/{source['head']}/{path}"
            add(source["head"], path, member)
            figure_pins.append({**source, "manifest": locator, "member": member})

    historical = json.loads(flat[f"{BASE}/verification-addendum-05/selection.json"])["preserved_history"]
    for material in historical:
        assert digest(blob(repo, material["head"], material["locator"])) == material["sha256"]
    measured = claims(flat)
    catalogue = {
        "scope": "private working addendum review",
        "draft_head": manuscript_head, "technical_evidence_cutoff": cutoff, "previous_archive": predecessor,
        "git_files": [metadata[name] for name in sorted(metadata)],
        "figure_source_pins": figure_pins, "historical_source_pins": historical, "relative_links_verified": len(links),
        "protected_originals_included": 0, "empirical_endpoints_added": 0, "external_review": "open",
    }
    entries["catalogue.json"] = encode(catalogue)
    entries["claim-checks.json"] = encode(measured)
    entries[previous.name] = previous_bytes
    entries["README.md"] = (
        "# AgentCottage local addendum 08 review packet\n\n"
        f"[Working addendum 08](supplement/{PAPER}) links the evidence at its technical cutoff. "
        "Use the catalogue for each figure's exact version and the linked machine checks for scope. "
        "The prior private review packet is included unchanged. "
        "Verify the extracted checksums, then use the bounded replay script under the addendum evidence directory.\n"
    ).encode()
    entries["SHA256SUMS"] = "".join(f"{digest(raw)}  {path}\n" for path, raw in sorted(entries.items())).encode()
    output.mkdir()
    for member, raw in entries.items():
        target = output / member
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(raw)
    return {
        "draft_head": manuscript_head, "technical_evidence_cutoff": cutoff, "exact_git_files": len(metadata),
        "versioned_git_files": sum(name.startswith("versioned/") for name in metadata),
        "relative_links_verified": len(links), "figure_source_pins": len(figure_pins),
        "historical_source_pins": len(historical), "outer_checksum_files": len(entries) - 1,
        "protected_originals_included": 0, "empirical_endpoints_added": 0,
    }


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Restore verification assertions to prepare this packet.")
    root, head, previous, destination = sys.argv[1:]
    print(json.dumps(stage(Path(root), head, Path(previous), Path(destination)), indent=2, sort_keys=True))

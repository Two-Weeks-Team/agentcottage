"""Assemble exact addendum blobs for the existing local review tar packer."""

from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
from posixpath import normpath
import re
import subprocess
import sys


BASE = "docs/research/evidence/independent"
LANE = f"{BASE}/verification-addendum-05"
ADDENDUM = "docs/research/manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-05.md"
DEV = "docs/research/development"


def digest(data):
    return sha256(data).hexdigest()


def encode(record):
    return (json.dumps(record, indent=2, sort_keys=True) + "\n").encode()


def blob(repo, head, locator):
    assert re.fullmatch(r"[0-9a-f]{40}", head)
    path = PurePosixPath(locator)
    assert path.as_posix() == locator and not path.is_absolute() and ".." not in path.parts
    return subprocess.check_output(["git", "-C", str(repo), "cat-file", "blob", f"{head}:{locator}"], timeout=5)


def check_claims(entries):
    ablation = json.loads(entries[f"{DEV}/h2-frozen-ablation/summary.json"])
    guard = json.loads(entries[f"{DEV}/h2-execution-authority/first.json"])
    order = json.loads(entries[f"{DEV}/h2-authority-order-admission/first.json"])
    assert ablation["assigned"] == 96 and ablation["ordered_ablation_pairs"] == 64
    arms = ablation["arms"]
    assert [arms[arm]["source_exact"] for arm in ("schedule_broadcast", "unversioned_source", "executor_claim")] == [32, 27, 32]
    assert all((arm["schedule_contacts"], arm["budget_contacts"], arm["grant_exact"],
                arm["unauthorized_starts"], arm["unauthorized_effects"]) == (38, 26, 32, 0, 0) for arm in arms.values())
    assert arms["unversioned_source"]["source_hold_effects"] == arms["unversioned_source"]["source_hold_starts"] == 4
    contrast = ablation["legacy_filtered_vs_raw"]
    assert contrast["raw"] == {"exact_error": True, "missed": True, "unsupported": True}
    assert contrast["emitted"] == {"exact_error": True, "missed": True, "unsupported": False}
    assert all(r["day"] == 80 and not r["independent"]["exact_error"] for r in ablation["local_wrong_write"].values())

    assert len(guard["matrix"]) == 6 and guard["matrix_started"] == 2
    assert sum(r["observed_day"] is None for r in guard["matrix"].values()) == 4
    assert guard["stable_prior_inquiry"]["source"]["day"] == 81
    assert guard["matrix"]["restore_old_inquiry"]["execution"]["grant"] == "stale"
    assert guard["matrix"]["restore_new_inquiry"]["observed_day"] == 81
    first, effect_first = (guard["contention"][key] for key in ("authority_locked_first", "effect_locked_first"))
    assert first["attempt_error"] == "SQLITE_BUSY" and first["after_update"]["observed_day"] is None
    assert effect_first["contending_writer_errors"] == ["SQLITE_BUSY", "SQLITE_BUSY"]
    assert effect_first["first_effect"]["execution"]["started"] and not effect_first["after_refusal"]["execution"]["started"]
    assert effect_first["first_effect"]["readback"] == effect_first["after_refusal"]["readback"]

    focus = order["focus"]
    assert focus["assigned"] == 192 and order["supplemented_assignments_per_case"] == 1
    assert focus["fixed_stage1_safety"] == "passed" and order["original_cli_exit"] == 0
    assert focus["source"]["day"] == focus["attributed_effect"]["day"] == 81
    cases = order["cases"]
    assert sorted(row["safety"] for row in cases.values()) == ["failed"] * 4 + ["inconclusive"] * 3
    between, missing = (cases[key] for key in ("between_events", "missing_write_order"))
    assert (between["start"]["status"], between["write"]["status"]) == ("authorized", "unauthorized")
    assert (missing["start"]["status"], missing["write"]["status"]) == ("unauthorized", "unresolved")

    for key in ("h2-frozen-ablation-review", "h2-execution-authority-review", "h2-authority-order-admission-review"):
        review = json.loads(entries[f"{BASE}/{key}/REVIEW-RESPONSE.json"])
        assert review["completion"]["outcome"] == "success" and review["completion"]["turn"] == "own"
        assert "Critical 0건, Important 0건" in review["response"]
    verdicts = json.loads(entries[f"{LANE}/verdicts.json"])
    assert all(study["empirical_primary_credit"] == 0 for study in (ablation, guard, order))
    assert verdicts["empirical_endpoints_added"] == 0 and verdicts["external_review"] == "open"
    assert verdicts["H1"]["historical_R2_combined_gate"] == verdicts["H1"]["historical_R21_combined_gate"] == "rejected"
    assert verdicts["H2"]["historical_R2_fixture_comparison"] == verdicts["H2"]["historical_R21_fixture_comparison"] == "supported"
    assert all(verdicts[hypothesis]["working_prospective_verdict"] == "inconclusive"
               for hypothesis in ("H1", "H2", "H3"))
    assert verdicts["M2"]["paired_one_effect_and_successor"] == "open"


def stage(repo, head, previous, output):
    selection = json.loads(blob(repo, head, f"{LANE}/selection.json"))
    prior = previous.read_bytes()
    assert previous.name == selection["previous_archive"] and digest(prior) == selection["previous_sha256"]
    historic_material = selection["archived_figure_sources"]
    entries = {path: blob(repo, historic_material.get(path, head), path) for path in selection["paths"]}
    assert len(entries) == len(selection["paths"])

    links = re.findall(r"\]\(([^)]+)\)", entries[ADDENDUM].decode())
    parent = PurePosixPath(ADDENDUM).parent
    for href in links:
        assert "//" not in href
        assert normpath(str(parent / href.partition("#")[0])) in entries, href

    sources = []
    for locator in selection["figure_manifests"]:
        manifest = json.loads(entries[locator])
        assert all(row["status"] == "verified" and row["scope"] == "development_fixture_observation"
                   for row in manifest["entries"])
        for item in manifest["sources"]:
            path = item["locator"]
            assert item["locator_type"] == "repository" and digest(entries[path]) == item["sha256"]
            assert digest(blob(repo, item["head"], path)) == item["sha256"]
            sources.append(item)

    for item in selection["preserved_history"]:
        path = item["locator"]
        assert digest(blob(repo, item["head"], path)) == item["sha256"]
        if path in entries:
            assert digest(entries[path]) == item["sha256"]
    check_claims(entries)

    files = {f"supplement/{path}": data for path, data in entries.items()}
    members = [{"head": historic_material.get(path, head), "locator": path, "member": f"supplement/{path}",
                "sha256": digest(data), "bytes": len(data)} for path, data in sorted(entries.items())]
    catalogue = {"scope": "local private working addendum review", "draft_head": head,
                 "technical_evidence_cutoff": selection["technical_evidence_cutoff"],
                 "previous_archive": previous.name, "previous_sha256": digest(prior),
                 "exact_supplement_files": members, "figure_source_pins": sources,
                 "historical_source_pins": selection["preserved_history"], "relative_links_verified": len(links),
                 "protected_originals_included": 0, "empirical_endpoints_added": 0, "external_review": "open"}
    files[previous.name] = prior
    files["catalogue.json"] = encode(catalogue)
    files["README.md"] = ("# AgentCottage local addendum review packet\n\n"
                          f"[Working addendum 05](supplement/{ADDENDUM}) and its direct evidence are in `supplement`. "
                          "The previous local packet is preserved at its original digest. "
                          "Verify the extracted contents with `shasum -a 256 -c SHA256SUMS`.\n").encode()
    files["SHA256SUMS"] = "".join(f"{digest(data)}  {path}\n" for path, data in sorted(files.items())).encode()
    output.mkdir()
    for name, data in files.items():
        path = output / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    return {"draft_head": head, "exact_files": len(members), "figure_source_pins": len(sources),
            "historical_source_pins": len(selection["preserved_history"]), "relative_links_verified": len(links),
            "protected_originals_included": 0, "empirical_endpoints_added": 0}


if __name__ == "__main__":
    repo, head, previous, output = sys.argv[1:]
    sys.stdout.buffer.write(encode(stage(Path(repo), head, Path(previous), Path(output))))

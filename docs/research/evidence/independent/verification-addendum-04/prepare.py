"""Stage exact local review files for the existing deterministic evidence packer."""

from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys


DIRECTORY = Path(__file__).parent
ADDENDUM = "docs/research/manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-04.md"
SELECTION = "docs/research/evidence/independent/verification-addendum-04/selection.json"
FIGURES = "docs/research/evidence/independent/image-manifest.{}.json"


def blob(repo, head, path):
    assert re.fullmatch(r"[0-9a-f]{40}", head)
    rel = PurePosixPath(path)
    assert rel.as_posix() == path and not rel.is_absolute() and ".." not in rel.parts
    return subprocess.check_output(["git", "-C", str(repo), "cat-file", "blob", f"{head}:{path}"], timeout=5)


def digest(data):
    return sha256(data).hexdigest()


def encode(value):
    return (json.dumps(value, ensure_ascii=False, sort_keys=True, indent=2) + "\n").encode()


def check_claims(entries):
    lane = "docs/research/development"
    h1 = json.loads(entries[f"{lane}/h1-signed-registry-cross/summary.json"])
    h3 = json.loads(entries[f"{lane}/h3-draw-provenance/summary.json"])
    h1_report = json.loads(entries["docs/research/evidence/independent/h1-signed-registry-cross-review/REVIEW-RESPONSE.json"])
    assert h1_report["wait"]["outcome"] == "success" and "Critical 0건, Important 0건" in h1_report["response"]
    assert h1["empirical_primary_credit"] == h3["empirical_credit"] == 0
    for profile, selective, physical in (("complete", 16, 86), ("intermittent", 23, 93), ("unavailable", 30, 100)):
        row = h1["profiles"][profile]
        assert row["charges"] == {"candidate": 18, "schedule_broadcast": 26, "frozen_r21": selective,
                                  "independent_comparator": 26}
        assert row["physical"] == physical and row["comparisons"] == 3
    adverse = h1["profiles"]["unavailable-as-intermittent"]
    assert adverse["physical"] == 100 and adverse["comparisons"] == 0 and len(adverse["registry_issues"]) == 2
    assert all(row["h2_assigned"] == 48 and row["h2_unresolved"] == 1 for row in h1["profiles"].values())
    full, short = h3["complete"], h3["incomplete"]
    assert full["observed_records"] == 1176000 and full["observed_cells"] == 98 and full["assigned_sizes"] == 49
    assert (full["numerical_only_nominal"], full["numerical_only_adjusted"]) == (12, 13)
    assert short["assigned_sizes"] == 49 and short["selected"] is None
    assert short["observed_incomplete"] == {"boundary_at_12": 11999, "alternative_at_13": None}
    assert set(h3["adverse"]) == {"same-mask-clone", "swapped-masks"}
    assert all(control["ordered_admission"] == "refused" and not control["scorer_invoked_after_refusal"]
               and control["aggregate"]["runs_sha256"] == full["runs_sha256"]
               and control["aggregate"]["output_sha256"] == full["output_sha256"] for control in h3["adverse"].values())


def stage(repo, head, previous, output):
    raw_selection = (DIRECTORY / "selection.json").read_bytes()
    assert raw_selection == blob(repo, head, SELECTION)
    selection = json.loads(raw_selection)
    previous_data = previous.read_bytes()
    assert previous.name == selection["previous_archive"] and digest(previous_data) == selection["previous_sha256"]
    entries = {path: blob(repo, head, path) for path in selection["paths"]}
    assert len(entries) == len(selection["paths"])
    paper = PurePosixPath(ADDENDUM)
    links = re.findall(r"\]\(([^)]+)\)", entries[ADDENDUM].decode())
    for href in links:
        assert "//" not in href
        target = ((repo / paper.parent) / href.partition("#")[0]).resolve().relative_to(repo).as_posix()
        assert target in entries, href
    manifest_sources = []
    for figure in ("h1-signed-registry-cross", "h3-draw-provenance"):
        figure_manifest = json.loads(entries[FIGURES.format(figure)])
        for item in figure_manifest["sources"]:
            path = item["locator"]
            assert item["locator_type"] == "repository"
            assert digest(blob(repo, item["head"], path)) == digest(entries[path]) == item["sha256"]
            manifest_sources.append(item)
    check_claims(entries)
    members = [{"head": head, "locator": path, "member": f"supplement/{path}",
                "sha256": digest(data), "bytes": len(data)} for path, data in sorted(entries.items())]
    catalogue = {"scope": "local private working addendum review", "source_head": head,
                 "technical_evidence_cutoff": selection["technical_evidence_cutoff"],
                 "previous_archive": previous.name, "previous_archive_sha256": digest(previous_data),
                 "exact_supplement_files": members, "figure_source_pins": manifest_sources,
                 "relative_links_verified": len(links), "empirical_endpoints_added": 0,
                 "protected_originals_included": 0, "final_external_review": "open"}
    files = {f"supplement/{locator}": data for locator, data in entries.items()}
    files[previous.name] = previous_data
    files["catalogue.json"] = encode(catalogue)
    files["README.md"] = ("# AgentCottage local review packet\n\n"
                          f"[Working addendum 04](supplement/{ADDENDUM}) and its direct figure sources are in `supplement`. "
                          "The earlier review packet is preserved at its original digest. "
                          "Verify the extracted artifacts with `shasum -a 256 -c SHA256SUMS`.\n").encode()
    files["SHA256SUMS"] = "".join(f"{digest(data)}  {name}\n" for name, data in sorted(files.items())).encode()
    output.mkdir()
    for name, data in files.items():
        path = output / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    return catalogue


if __name__ == "__main__":
    checkout, head, prior, destination = sys.argv[1:]
    result = stage(Path(checkout).resolve(), head, Path(prior), Path(destination))
    print(encode({"head": result["source_head"], "exact_supplement_files": len(result["exact_supplement_files"]),
                  "figure_source_pins": len(result["figure_source_pins"]),
                  "relative_links_verified": result["relative_links_verified"],
                  "empirical_endpoints_added": result["empirical_endpoints_added"]}).decode(), end="")

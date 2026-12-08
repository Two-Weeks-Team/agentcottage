"""Build the local addendum review packet with the unchanged prior archive."""

from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
PACKER = "docs/research/evidence/independent/stage1-shared-development-broker/pack.py"
SELECTION = "docs/research/evidence/independent/verification-addendum-03/packet-sources.json"


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def assemble(repo, head, base, destination):
    assert re.fullmatch(r"[0-9a-f]{40}", head)
    selection = HERE / "packet-sources.json"
    plan = json.loads(selection.read_bytes())
    assert base.name == plan["base_archive"] and digest(base) == plan["base_sha256"]
    with TemporaryDirectory() as folder:
        folder = Path(folder)
        stage = folder / "stage"
        supplement = stage / "supplement"
        supplement.mkdir(parents=True)
        exact_tar = folder / "git-supplement.tar"
        with exact_tar.open("wb") as result:
            subprocess.run(
                ["git", "-C", str(repo), "archive", head, "--", *plan["paths"]],
                stdout=result, check=True, timeout=20,
            )
        with tarfile.open(exact_tar) as exact:
            assert all(member.isfile() or member.isdir() for member in exact.getmembers())
            exact.extractall(supplement, filter="data")
        archived_selection = supplement / SELECTION
        assert archived_selection.read_bytes() == selection.read_bytes()

        members = [{"member": str(path.relative_to(stage)), "locator": str(path.relative_to(supplement)),
                    "head": head, "sha256": digest(path), "bytes": path.stat().st_size}
                   for path in sorted(supplement.rglob("*")) if path.is_file()]
        shutil.copyfile(base, stage / base.name)
        register = {"source_head": head, "technical_evidence_cutoff": plan["technical_evidence_cutoff"],
                    "scope": "local private addendum package for review", "previous_archive": base.name,
                    "previous_archive_sha256": plan["base_sha256"], "exact_supplement_files": members,
                    "independent_review_of_addendum": "open", "final_external_review": "open",
                    "new_empirical_endpoints_admitted": 0, "protected_originals_included": 0}
        (stage / "catalogue.json").write_text(json.dumps(register, sort_keys=True, indent=2) + "\n")
        draft = "supplement/docs/research/manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-03.md"
        (stage / "README.md").write_text(
            "# AgentCottage working addendum review packet\n\n"
            f"[Working addendum 03]({draft}) and its checked sources are in `supplement`. "
            "The unchanged prior review archive carries the versioned manuscripts, historical figures and earlier review records. "
            "Use `catalogue.json` for the supplement's exact Git sources and `shasum -a 256 -c SHA256SUMS` on the extracted files.\n\n"
            "The added findings concern disclosed development fixtures. The independent review of this draft, the final external review, "
            "fresh H1 and H2 evaluation, representative contacts, the paired M2 pilot, and the H3 real studies remain open.\n",
            encoding="utf-8",
        )
        files = sorted(path for path in stage.rglob("*") if path.is_file())
        (stage / "SHA256SUMS").write_text("".join(f"{digest(path)}  {path.relative_to(stage)}\n" for path in files))
        subprocess.run([sys.executable, "-B", str(supplement / PACKER), str(stage), str(destination)],
                       check=True, timeout=25)
    return {"archive_sha256": digest(destination), "archive_bytes": destination.stat().st_size,
            "exact_supplement_files": len(members), "outer_checksum_files": len(files), "source_head": head,
            "previous_archive_sha256": plan["base_sha256"], "protected_originals_included": 0}


if __name__ == "__main__":
    _, checkout, head, base_archive, archive = sys.argv
    result = assemble(Path(checkout).resolve(), head, Path(base_archive).resolve(), Path(archive).resolve())
    print(json.dumps(result, indent=2, sort_keys=True))

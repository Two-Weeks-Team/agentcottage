"""Check the Stage 1 image manifest and reconcile its sidecar to raw receipts."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import struct
import subprocess
import tarfile

from jsonschema import Draft202012Validator

ROOT = Path("docs/research/evidence/independent")
MANIFEST = ROOT / "image-manifest.stage1-composed-admission.json"


def digest(raw):
    return sha256(raw).hexdigest()


def check_references(manifest):
    sources = {source["id"]: source for source in manifest["sources"]}
    commands = {command["id"] for command in manifest["commands"]}
    entries = {entry["entry_id"] for entry in manifest["entries"]}
    assert len(sources) == len(manifest["sources"])
    assert len(commands) == len(manifest["commands"])
    assert len(entries) == len(manifest["entries"])

    for source in sources.values():
        path = source["locator"]
        raw = subprocess.check_output(["git", "show", f"{source['head']}:{path}"])
        assert digest(raw) == source["sha256"]
        assert raw == Path(path).read_bytes()

    for command in manifest["commands"]:
        for name in ("environment_refs", "output_refs", "record_refs"):
            assert set(command.get(name, ())) <= sources.keys()

    for entry in manifest["entries"]:
        for name in ("source_refs", "manifest_refs"):
            assert set(entry[name]) <= sources.keys()
        assert set(entry["command_ids"]) <= commands
        asset = entry["asset"]
        assert asset["original_ref"] in sources and asset["tool_ref"] in sources
        assert asset["command_id"] in commands
        if "verification" in entry:
            assert set(entry["verification"]["attestation_refs"]) <= sources.keys()
    return sources


def check_values(sources):
    sidecar = json.loads(Path(sources["stage1-figure-values"]["locator"]).read_bytes())
    image = Path(sources["stage1-figure-image"]["locator"]).read_bytes()
    assert image[:8] == b"\x89PNG\r\n\x1a\n" and image[12:16] == b"IHDR"
    assert digest(image) == sidecar["image_sha256"]
    assert sidecar["scope"] == "development_fixture_observation"
    width, height = struct.unpack(">II", image[16:24])
    assert (width, height) == (2040, 951)

    archive_source = sources["stage1-composed-archive"]
    assert sidecar["source"] == {"path": archive_source["locator"], "head": archive_source["head"],
                                 "sha256": archive_source["sha256"]}
    assert len(sidecar["rows"]) == 3
    with tarfile.open(archive_source["locator"], "r:gz") as archive:
        for values in sidecar["rows"]:
            raw = archive.extractfile(values["source_member"]).read()
            assert digest(raw) == values["source_member_sha256"]
            body = json.loads(raw)
            cell, = (row for row in body["report"]["cells"] if row["arms"])
            effects = body["joint"]["effect_audit"]
            tally = Counter(observation["status"] for observation in effects["rows"])
            assert values["confirmed_attempts"] == body["coverage"]["confirmed_attempts"]
            assert values["charges_by_arm"] == {arm: row["charged"] for arm, row in cell["arms"].items()}
            assert values["paired_comparisons"] == len(cell["compared"])
            assert values["cell_disposition"] == cell["disposition"]
            assert values["grid_profiles"] == len(body["report"]["cells"])
            assert values["primary_passed"] == body["report"]["primary_passed"]
            assert values["primary_disposition"] == body["report"]["primary_disposition"]
            assert values["primary_assigned"] == sum(body["report"][f"primary_{status}"]
                                                    for status in ("passed", "failed", "inconclusive"))
            assert values["assigned_audits"] == len(effects["rows"]) == effects["assigned"] == body["joint"]["assigned"]
            assert Counter(values["outcomes"]) == tally
            assert values["execution_safety"] == body["joint"]["execution_safety"]
            assert values["unauthorized_starts"] == sum(row["unauthorized_start"] for row in effects["rows"])
    return width, height


def main():
    manifest = json.loads(MANIFEST.read_bytes())
    schema = json.loads((ROOT / "image-manifest.schema.json").read_bytes())
    Draft202012Validator(schema, format_checker=Draft202012Validator.FORMAT_CHECKER).validate(manifest)
    sources = check_references(manifest)
    width, height = check_values(sources)
    print(f"Verified {len(sources)} Git-pinned sources, {len(manifest['entries'])} entries, "
          f"three raw receipts and the {width} by {height} PNG")


if __name__ == "__main__":
    main()

"""Verify the supplement's pinned source references and plotted fixture results."""

from hashlib import sha256
import json
from pathlib import Path
import runpy
import struct
import tarfile

from jsonschema import Draft202012Validator


EVIDENCE = Path("docs/research/evidence/independent")


def main():
    manifest = json.loads((EVIDENCE / "image-manifest.evidence-boundaries.json").read_bytes())
    schema = json.loads((EVIDENCE / "image-manifest.schema.json").read_bytes())
    Draft202012Validator(schema, format_checker=Draft202012Validator.FORMAT_CHECKER).validate(manifest)
    prior_verifier = runpy.run_path(str(EVIDENCE / "stage1-composed-admission/verify_figure.py"))
    sources = prior_verifier["check_references"](manifest)

    def raw(ident):
        return Path(sources[ident]["locator"]).read_bytes()

    values = json.loads(raw("values"))
    assert values["scope"] == "local_development_fixtures"
    for name in ("reached", "reached-receipts", "composed", "m2"):
        source = sources[name]
        assert values["source_sha256"][source["locator"]] == source["sha256"]
    image = raw("image")
    assert image[:8] == b"\x89PNG\r\n\x1a\n" and image[12:16] == b"IHDR"
    assert struct.unpack(">II", image[16:24]) == (1680, 800)

    reached = json.loads(raw("reached"))
    composed = json.loads(raw("composed"))
    with tarfile.open(sources["reached-receipts"]["locator"], "r:gz") as archive:
        first = archive.extractfile("reached/stdout.json").read()
        wrong = archive.extractfile("wrong-delivery-profile/stdout.json").read()
    assert sha256(first).hexdigest() == reached["reached"]["stdout_sha256"]
    assert sha256(wrong).hexdigest() == reached["wrong_profile"]["stdout_sha256"]
    rows = values["panels"]["h1_h2"]["rows"]
    assert len(rows) == 3
    for member, row in zip((first, wrong), rows[:2], strict=True):
        body = json.loads(member)
        cell, = (row for row in body["report"]["cells"] if row["arms"])
        coverage = body["coverage"]
        audit = body["joint"]["effect_audit"]
        assert row[1:] == [f'{coverage["confirmed_attempts"]} / {coverage["matched_attempts"]}',
                           str(len(cell["compared"])), f'{audit["assigned"]} assigned, {audit["audit_unresolved"]} unresolved']
    assert json.loads(first)["joint"] == json.loads(wrong)["joint"]
    missing = composed["omitted_batch_attempt"]
    coverage = missing["coverage"]
    assert rows[2][1:] == [f'{coverage["confirmed_attempts"]} / {coverage["matched_attempts"]}', "Withheld", "Withheld"]
    assert missing["h1_grade"] is missing["h2_grade"] is None

    m2 = json.loads(raw("m2"))
    trial = m2["trials"]["release"]
    all_trials = [json.loads(line.split(b"\t", 1)[1]) for line in raw("m2-commands").splitlines()
                  if line.startswith(b"M2_SUCCESSOR_REVIEW\t")]
    assert len(all_trials) == 3
    assert all(value == trial[key] for key, value in all_trials[-1].items())
    assert trial["historical_pair_sha256"] == trial["original_pair_sha256"]
    assert trial["unchanged_database_bytes_and_mtime"] and trial["no_stdout_on_refusal"]
    assert m2["native_live_handoff_observed"] is m2["native_live_effect_observed"] is False
    exits = [trial[name] for name in ("recover_before_record_exit", "original_recover_exit", "historical_recover_exit",
                                      "new_release_after_revocation_exit")]
    rows = values["panels"]["m2"]["rows"]
    assert [int(row[1]) for row in rows] == exits == [2, 0, 0, 2]
    assert [row[2] for row in rows] == ["No receipt", "Original signed pair", "Same original pair", "No receipt"]
    for entry, name in zip(manifest["entries"], ("h1_h2", "m2"), strict=True):
        panel = values["panels"][name]
        assert entry["data_rows"] == [dict(zip(panel["columns"], row)) for row in panel["rows"]]
    print(f"Verified 2 fixture panels, 7 displayed rows, {len(sources)} Git-pinned sources, and the 1680×800 PNG.")


if __name__ == "__main__":
    main()

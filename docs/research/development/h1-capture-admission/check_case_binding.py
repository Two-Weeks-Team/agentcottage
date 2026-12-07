"""Verify a rehashed foreign terminal on a zero-dispatch public session."""

from copy import deepcopy
import json
from pathlib import Path
import sys

from replay import PARTS, capture, encoded, invoke, pin, retained_inputs


def main():
    binary, output = (Path(value).resolve() for value in sys.argv[1:3])
    legacy = sys.argv[3:] == ["--expect-original-acceptance"]
    output.mkdir()
    previous, cells = retained_inputs()
    profile = "mask-6-acquire"
    original = [json.loads(previous[f"{profile}/{part}.json"]) for part in PARTS]
    original_capture = capture(original, cells[6])
    valid = invoke(binary, output / "valid", original, original_capture)
    assert valid["audit"]["report"]["arms"]["candidate"]["standalone_contacts"] == 18
    assert valid["audit"]["report"]["candidate_contact_margin_met"] is True

    records = deepcopy(original)
    cell = json.loads(cells[6])
    enabled, = [
        row for row in cell["sessions"] if row["arm"] == "candidate" and
        row["trace"]["finished"]["relied_on_proof"] and not row["trace"]["contacts"]
    ]
    original_case = enabled["trace"]["finished"]["case_id"]
    foreign_case = next(row["root"] for row in cell["sessions"] if row["root"] != enabled["root"])
    enabled["trace"]["finished"]["case_id"] = foreign_case
    raw = encoded(cell)
    for row in records[3]["rows"]:
        row["proof_use_ref"] = f"{pin(raw)}/candidate/{row['root']}"
    modified = capture(records, raw.decode())
    patched = invoke(
        binary, output / "foreign-zero-dispatch", records, modified,
        error=None if legacy else "terminal case ID disagrees with the assigned root",
    )
    if legacy:
        assert patched["audit"]["report"] == valid["audit"]["report"]
    summary = {
        "scope": "public_zero_dispatch_case_binding",
        "original_case": original_case,
        "submitted_case": foreign_case,
        "dispatches": len(enabled["trace"]["contacts"]),
        "foreign_entry_exit": patched["exit"],
        "valid_candidate_contacts": valid["audit"]["report"]["arms"]["candidate"]["standalone_contacts"],
    }
    print(json.dumps(summary, sort_keys=True))


if __name__ == "__main__":
    main()

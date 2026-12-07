"""Exercise the linked scorer on the pinned public H1/H2 preparation."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tarfile

PREPARED = Path("docs/research/development/linked-capture-admission/prepared-inputs.tar.gz")


def encoded(value):
    return (json.dumps(value, separators=(",", ":"), sort_keys=True) + "\n").encode()


def pin(data):
    return sha256(data).hexdigest()


def invoke(binary, out, plan, observations, expected, reason=None):
    out.mkdir()
    args = [str(binary), "score-h1-h2-linked-development"]
    for name, value in (("plan", plan), ("observations", encoded(observations))):
        path = out / f"{name}.json"
        path.write_bytes(value)
        args.extend((str(path), pin(value)))
    result = subprocess.run(args, capture_output=True, timeout=5, check=False)
    (out / "stdout.json").write_bytes(result.stdout)
    (out / "stderr.log").write_bytes(result.stderr)
    assert result.returncode == expected, (out.name, result.returncode, result.stderr[:160])
    if reason is not None:
        assert not result.stdout and reason in result.stderr.decode(), out.name
        return {"exit": expected, "reason": result.stderr.decode().strip()}
    assert not result.stderr
    return {"exit": expected, "score": json.loads(result.stdout)}


def main():
    binary, out = (Path(value).resolve() for value in sys.argv[1:])
    out.mkdir(parents=True)
    with tarfile.open(PREPARED) as archive:
        plan = archive.extractfile("plan.json").read()
        observations = json.load(archive.extractfile("observations.json"))
    valid = invoke(binary, out / "valid", plan, observations, 1)
    score = valid["score"]
    h1, h2 = score["h1"], score["h2"]
    assert h1["arms"]["candidate"]["standalone_contacts"] == 18
    assert h1["arms"]["schedule_broadcast"]["standalone_contacts"] == 26
    assert h1["candidate_contact_margin_met"]
    assert (h2["assigned"], h2["audit_unresolved"], h2["audit_complete"]) == (24, 1, False)
    assert all(row["source_exact"] and row["execution_grant_exact"] for row in h2["rows"])
    assert sum(row["started"] for row in h2["rows"]) == 16
    wrong, = [row for row in h2["rows"] if row["scope"]["run"] == "linked-candidate-fixed-ordinary-1"]
    assert wrong["status"] == "verified_write" and wrong["actual_effect"]["day"] == 80
    assert wrong["attribution"]["effect_differs_from_selection"]
    assert wrong["attribution"]["independently_attributed_effect"]["day"] == 80
    assert wrong["reference_confirmation"] is None and wrong["executor"]["unsupported"]
    pending, = [row for row in h2["rows"] if row["status"] == "unresolved"]
    assert pending["scope"]["run"] == "linked-schedule_broadcast-fixed-ordinary-1"
    assert "actual_effect" not in pending

    swapped = deepcopy(observations)
    a, b = swapped["origins"][:2]
    asserted = observations["h2"]["records"]["rows"]
    assert a["root"] == b["root"] and a["arm"] != b["arm"]
    assert asserted[0]["inquiry"] == asserted[1]["inquiry"]
    a["arm"], b["arm"] = b["arm"], a["arm"]
    foreign_cell = deepcopy(observations)
    foreign_cell["origins"][0]["cell_sha256"] = "0" * 64
    absent = deepcopy(observations)
    absent["origins"].pop()
    reused = deepcopy(observations)
    reused["origins"].append(deepcopy(reused["origins"][0]))
    changed_source = deepcopy(observations)
    changed_source["h2"]["records"]["rows"][0]["inquiry"]["source"]["day"] = 82
    substituted_capture = deepcopy(changed_source)
    captured = substituted_capture["h2"]["capture"]["rows"][0]
    terminal = json.loads(captured["inquiry_terminal_json"])
    terminal["source"]["day"] = 82
    captured["inquiry_terminal_json"] = encoded(terminal).decode()
    refusals = {
        label: invoke(binary, out / label, plan, altered, 2, reason)
        for label, altered, reason in (
            ("swapped-arm", swapped, "origin disagrees with the assigned arm or root"),
            ("foreign-cell", foreign_cell, "origin disagrees with the captured broker cell"),
            ("missing-origin", absent, "missing execution origin"),
            ("reused-run", reused, "duplicate execution origin"),
            ("changed-source", changed_source, "inquiry decision disagrees with the captured terminal"),
            ("substituted-capture", substituted_capture, "H1 and H2 terminal decisions disagree"),
        )
    }
    (out / "summary.json").write_bytes(encoded({
        "scope": "public_h1h2_linked_capture_development",
        "prepared_input_sha256": pin(PREPARED.read_bytes()), "valid": valid, "refusals": refusals,
    }))


if __name__ == "__main__":
    main()

"""Reproduce the declared source-outcome scope control on a public fixture."""

import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


STUDY = Path(__file__).resolve().parent
INPUTS = ("plan", "oracle", "runs", "roster", "cost", "scope", "observations")
ROLES = ("custodian", "launcher", "meter")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def fixture(archive, contract):
    raw = archive.read_bytes()
    assert digest(raw) == contract["archive_sha256"]
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as source:
        inputs = {name: source.extractfile(f"complete/{name}.json").read() for name in INPUTS}
        first = source.extractfile("complete/stdout.json").read()
    return inputs, first


def vary(original, change):
    inputs = dict(original)
    runs = json.loads(inputs["runs"])
    cell, = runs["cells"]
    row, = [row for row in cell["outcomes"] if row["arm"] == change["arm"] and row["root"] == change["root"]]
    assert row["source"] == {"disposition": "select", "day": change["old_day"]}
    row["source"]["day"] = change["new_day"]
    inputs["runs"] = canonical(runs)

    cost = json.loads(inputs["cost"])
    roster = json.loads(inputs["roster"])
    common = {
        "domain": "agentcottage.h1.physical-cost-signature.v2",
        "plan_sha256": digest(inputs["plan"]), "roster_sha256": digest(inputs["roster"]),
        "broker_cell_sha256": digest(inputs["runs"]),
    }
    payloads = (cost["assignments"], cost["launches"],
                {"meter": cost["meter"], "allocation_pins": cost["allocation_pins"]})
    for index, (role, payload) in enumerate(zip(ROLES, payloads), 11):
        key = Ed25519PrivateKey.from_private_bytes(bytes([index]) * 32)
        assert key.public_key().public_bytes_raw().hex() == roster[role]["public_key_hex"]
        statement = {**common, "role": role, "item_sha256": digest(canonical(payload))}
        cost["signatures"][role] = key.sign(canonical(statement)).hex()
    inputs["cost"] = canonical(cost)
    return inputs


def invoke(binary, folder, inputs):
    folder.mkdir()
    args = [str(binary), "score-h1-crossed-transport-covered-development"]
    pins = {}
    for name in INPUTS:
        path = folder / f"{name}.json"
        data = inputs[name]
        pins[name] = digest(data)
        path.write_bytes(data)
        args.extend([str(path), pins[name]])
    result = subprocess.run(args, timeout=20, capture_output=True, check=False)
    (folder / "stdout.json").write_bytes(result.stdout)
    (folder / "stderr.log").write_bytes(result.stderr)
    (folder / "exit.txt").write_text(f"{result.returncode}\n")
    assert not result.stderr, result.stderr
    return result, pins


def check(result, oracle, expected):
    assert result.returncode == expected["scorer_exit"]
    doc = json.loads(result.stdout)
    coverage = doc["coverage"]
    assert not coverage["issues"]
    assert coverage["confirmed_attempts"] == oracle["confirmed"]
    assert coverage["matched_attempts"] == oracle["matched"]
    assert coverage["cancelled_before_send"] == oracle["cancelled_before_send"]
    cells = doc["report"]["cells"]
    assert len(cells) == oracle["assigned_profiles"]
    cell = cells[0]
    assert cell["disposition"] == expected["cell_disposition"]
    candidate = cell["arms"]["candidate"]
    assert candidate["exact"] == expected["candidate_exact"]
    assert candidate["charged"] == oracle["candidate_charges"]
    assert cell["arms"]["schedule_broadcast"]["charged"] == oracle["broadcast_charges"]
    return {
        "coverage": coverage, "scorer_exit": result.returncode, "assignment_count": len(cells),
        "cell_disposition": cell["disposition"], "candidate_exact": candidate["exact"],
        "candidate_charges": candidate["charged"], "source_errors": candidate["source_errors"],
    }


def main():
    binary, archive, output = (Path(arg).resolve() for arg in sys.argv[1:])
    contract = json.loads((STUDY / "contract.json").read_bytes())
    original, archived_score = fixture(archive, contract)
    variant = vary(original, contract["variation"])
    assert {field for field in INPUTS if original[field] != variant[field]} == {"runs", "cost"}
    output.mkdir()
    original_run, original_pins = invoke(binary, output / "control", original)
    variant_run, variant_pins = invoke(binary, output / "variant", variant)
    assert original_run.stdout == archived_score
    oracle = contract["oracle"]
    fixed = check(original_run, oracle, oracle["control"])
    changed = check(variant_run, oracle, oracle["variant"])
    assert fixed["coverage"] == changed["coverage"]
    assert changed["source_errors"] == [contract["variation"]["root"]]
    report = {
        "scope": "fixed synthetic transport observation and submitted source comparison",
        "input_pins": {"control": original_pins, "variant": variant_pins},
        "observer_bytes_equal": original["observations"] == variant["observations"],
        "control": fixed, "variant": changed,
    }
    (output / "summary.json").write_text(json.dumps(report, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()

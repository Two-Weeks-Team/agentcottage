from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tarfile


PINS = {
    "binary": "ec48101cb784193892f0f1a3248f49629d595b0eddeb23d122a8e4783b00d86b",
    "older_receipts": "773dda8ace89dddf065937e7e026244c0e949707b4feabb7ad797d1fe856ae0a",
    "legacy_traces": "aee443d27ca868aa73a8c6004fa443b47749bb3b9514cdfe1f8d1eded58b612f",
    "inventory": "1e241035a490890660f082a02563b21c02a670dc264113fde7e8f002a62ad4c7",
}


def digest(value):
    return sha256(value).hexdigest()


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def invoke(binary, output, label, frame, scope_pin):
    origin = frame["reply"]["origin_ref"]
    args = ["validate-broker-response-development", "1", "registry", "registry", origin, scope_pin]
    stdin = encode(frame) + "\n"
    result = subprocess.run([binary, *args], input=stdin.encode(), capture_output=True, timeout=4, check=False)
    record = {"label": label, "argv": ["PINNED-BINARY", *args], "stdin": stdin,
              "exit": result.returncode, "stdout": result.stdout.decode(), "stderr": result.stderr.decode()}
    with (output / "argv-and-streams.jsonl").open("a") as stream:
        stream.write(encode(record) + "\n")
    return record


binary, older, traces, inventory, output = [Path(arg).resolve() for arg in sys.argv[1:]]
output.mkdir()
for item, pin in zip((binary, older, traces, inventory), PINS.values(), strict=True):
    assert digest(item.read_bytes()) == pin
roots = json.loads(inventory.read_bytes())["inventory"]["roots"]
legacy = {}
with gzip.open(traces, "rt") as stream:
    for row in map(json.loads, stream):
        if row["mask"] == 0 and row["arm"] == "selective" and row["root"].startswith("public-closure-"):
            assert row["root"] not in legacy
            phase, = (phase for phase in row["phases"] if phase["phase"] == "registry")
            exchange, = (event for event in row["exchanges"] if event["kind"] == "registry")
            assert phase["input"]["coverage"] == exchange["reply"]["body"]
            legacy[row["root"]] = phase["input"]["coverage"]
assert len(legacy) == len(roots) == 4

with tarfile.open(older, "r:gz") as archive:
    source = json.load(archive.extractfile("source.json"))
    older_score = json.load(archive.extractfile("stdout.json"))
assert older_score["registry_inventory_sha256"] == PINS["inventory"]
archived_frames = {}
for row in source["processes"]:
    if ".frozen_r21.public-closure-" not in row["run"]:
        continue
    for read in row["reads"]:
        envelope = json.loads(read["envelope_json"])
        frame = json.loads(envelope["frame_json"])
        if frame["endpoint"] == "registry":
            archived_frames[row["run"].rsplit(".", 1)[1]] = frame
assert set(archived_frames) == {"public-closure-0"}
template = archived_frames["public-closure-0"]
assert template["reply"]["claim_json"] == encode(legacy["public-closure-0"])

results = []
invocations = []
committed = {row["available_claim_sha256"] for row in roots}
for root in roots:
    case = root["root"]
    claim = encode(legacy[case])
    claim_pin = digest(claim.encode())
    assert claim_pin == root["available_claim_sha256"]
    frame = deepcopy(template)
    frame["scope_sha256"] = root["directory_sha256"]
    frame["reply"]["claim_json"] = claim
    canonical = invoke(binary, output, case + "-canonical", frame, frame["scope_sha256"])
    assert canonical["exit"] == 0 and not canonical["stderr"]
    normalized = json.loads(canonical["stdout"])
    assert normalized["outcome"] == "delivered" and not normalized["stop"]
    assert normalized["registry_coverage"] == legacy[case]
    frame["reply"]["claim_json"] += " "
    altered_pin = digest(frame["reply"]["claim_json"].encode())
    assert altered_pin not in committed
    altered = invoke(binary, output, case + "-whitespace", frame, frame["scope_sha256"])
    assert altered["exit"] == 0 and not altered["stderr"] and altered["stdout"] == canonical["stdout"]
    invocations.extend((canonical, altered))
    results.append({"root": case, "reconstructed_claim_sha256": claim_pin, "inventory_match": True,
                    "whitespace_claim_sha256": altered_pin, "whitespace_inventory_match": False,
                    "same_normalized_bytes": True, "registry_read_in_older_fixture": case in archived_frames})

wrong_scope = invoke(binary, output, "wrong-directory-scope", template, roots[1]["directory_sha256"])
assert wrong_scope["exit"] == 2 and not wrong_scope["stdout"]
assert "broker reply does not match its dispatch" in wrong_scope["stderr"]
invocations.append(wrong_scope)
summary = {"scope": "public development reconstruction of registry payload content", "pins": PINS,
           "registry_roots": results, "actual_registry_reads_in_older_fixture": len(archived_frames),
           "historical_missing_reads_repaired": 0, "new_authenticated_deliveries": 0,
           "wrong_scope_exit": wrong_scope["exit"], "bare_broker_invocations": len(invocations)}
(output / "summary.json").write_text(json.dumps(summary, sort_keys=True, indent=2) + "\n")

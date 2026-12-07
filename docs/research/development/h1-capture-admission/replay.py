"""Check H1 cost drafts against the retained public broker and charge capture."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tarfile

STUDY = Path("docs/research/development")
ROOT_BASIS = STUDY / "h1-root-proof-basis/first.tar.gz"
PRELOAD = STUDY / "h1-preloaded-proof/first.tar.gz"
PARTS = ("policy", "meter", "allocation", "basis")


def encoded(value):
    return (json.dumps(value, ensure_ascii=False, separators=(",", ":")) + "\n").encode()


def pin(data):
    return sha256(data).hexdigest()


def retained_inputs():
    with tarfile.open(ROOT_BASIS) as archive:
        root = {
            member.name.removeprefix("./"): archive.extractfile(member).read()
            for member in archive if member.isfile()
        }
    with tarfile.open(PRELOAD) as archive:
        cells = {}
        for line in archive.extractfile("role-1/captures.jsonl"):
            row = json.loads(line)
            if row["preload"] == "available":
                cells[row["mask"]] = line.decode()
    return root, cells


def capture(bundle, raw):
    policy, meter, allocation, basis = bundle
    return {
        "schema": "agentcottage.h1.preloaded-proof-capture-development.v1",
        "profile": policy["profile"],
        "cell_json": raw,
        "meter": meter,
        "allocation": allocation,
        "proof_basis": basis,
    }


def invoke(binary, out, bundle, source_capture=None, error=None):
    out.mkdir()
    command = (
        "audit-h1-root-proof-ledger-development" if source_capture is None
        else "audit-h1-captured-root-proof-ledger-development"
    )
    args = [str(binary), command]
    files = dict(zip(PARTS, bundle, strict=True))
    if source_capture is not None:
        files["capture"] = source_capture
    for key, value in files.items():
        path = out / f"{key}.json"
        raw = encoded(value)
        path.write_bytes(raw)
        args.extend((str(path), pin(raw)))
    run = subprocess.run(args, capture_output=True, timeout=5, check=False)
    (out / "stdout.json").write_bytes(run.stdout)
    (out / "stderr.log").write_bytes(run.stderr)
    if error is not None:
        assert run.returncode == 2 and not run.stdout and error in run.stderr.decode(), out.name
        return {"exit": 2, "reason": run.stderr.decode().strip()}
    assert run.returncode == 0 and not run.stderr, (out.name, run.returncode, run.stderr[:160])
    return {"exit": 0, "audit": json.loads(run.stdout)}


def main():
    binary, out = (Path(value).resolve() for value in sys.argv[1:])
    out.mkdir(parents=True)
    reference, cells = retained_inputs()
    results = {}
    for profile, mask, charged in (
        ("mask-6-acquire", 6, 18), ("mask-6-refresh", 6, 19), ("mask-3-refresh", 3, 18),
    ):
        bundle = [json.loads(reference[f"{profile}/{part}.json"]) for part in PARTS]
        source = capture(bundle, cells[mask])
        legacy = invoke(binary, out / f"legacy-{profile}", bundle)
        admitted = invoke(binary, out / profile, bundle, source)
        assert (out / f"legacy-{profile}" / "stdout.json").read_bytes() == reference[f"{profile}/stdout.json"]
        assert admitted["audit"]["report"] == legacy["audit"]["report"]
        assert admitted["audit"]["capture_sha256"] == pin(encoded(source))
        report = admitted["audit"]["report"]
        assert report["arms"]["candidate"]["standalone_contacts"] == charged
        assert report["arms"]["schedule_broadcast"]["standalone_contacts"] == 26
        assert report["candidate_contact_margin_met"] == (charged <= 18)
        results[profile] = admitted
        if profile != "mask-6-refresh":
            continue

        reference_changed = deepcopy(bundle)
        reference_changed[3]["rows"][0]["proof_use_ref"] = "unresolved-proof-reference"
        reliance_hidden = deepcopy(bundle)
        affected = reliance_hidden[3]["rows"].pop(0)
        row, = [r for r in reliance_hidden[0]["rows"] if
                (r["arm"], r["root"]) == (affected["arm"], affected["root"])]
        row["relied_on_proof"] = False
        undercharge = deepcopy(bundle)
        removed = "prepare-refresh-1"
        undercharge[1]["requests"] = [event for event in undercharge[1]["requests"] if event["id"] != removed]
        undercharge[2]["rows"] = [event for event in undercharge[2]["rows"] if event["request_id"] != removed]
        for basis in undercharge[3]["rows"]:
            basis["requests"] = [request for request in basis["requests"] if request != removed]
        bad_allocation = deepcopy(bundle)
        allocation, = [r for r in bad_allocation[2]["rows"] if r["request_id"] == removed]
        allocation["beneficiaries"].append("schedule_broadcast")
        for label, amended, reason in (
            ("reference", reference_changed, "proof-use reference disagrees"),
            ("reliance", reliance_hidden, "proof reliance disagrees"),
            ("undercharge", undercharge, "meter disagrees"),
            ("allocation", bad_allocation, "allocation disagrees"),
        ):
            old = invoke(binary, out / f"legacy-{label}", amended)
            observed = old["audit"]["report"]["arms"]["candidate"]["standalone_contacts"]
            assert observed == (18 if label == "undercharge" else 19)
            results[label] = {
                "old_candidate_contacts": observed,
                "admission": invoke(binary, out / label, amended, source, reason),
            }
        for label, missing in (("missing-session", True), ("duplicate-session", False)):
            changed = dict(source)
            cell = json.loads(source["cell_json"])
            if missing:
                cell["sessions"].pop()
            else:
                cell["sessions"].append(cell["sessions"][0])
            changed["cell_json"] = encoded(cell).decode()
            reason = "missing captured policy session" if missing else "duplicate captured policy session"
            results[label] = invoke(binary, out / label, bundle, changed, reason)
    (out / "summary.json").write_bytes(encoded({
        "scope": "public_h1_preloaded_capture_admission", "root_basis_sha256": pin(ROOT_BASIS.read_bytes()),
        "preload_sha256": pin(PRELOAD.read_bytes()), "results": results,
    }))


if __name__ == "__main__":
    main()

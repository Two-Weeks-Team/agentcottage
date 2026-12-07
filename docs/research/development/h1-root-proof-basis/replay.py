"""Replay root-level proof provenance on retained public H1 captures."""

from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys
import tarfile

LEDGER = Path("docs/research/development/h1-stream-ledger")
PRELOAD = Path("docs/research/development/h1-preloaded-proof")
sys.path.insert(0, str(LEDGER))
from fixtures import encoded, sha
from rehearse import account_inputs, audit

INPUTS = ("policy", "meter", "allocation", "basis")


def run(binary, directory, bundle, failure=None, bad_basis_pin=False):
    directory.mkdir()
    args = [str(binary), "audit-h1-root-proof-ledger-development"]
    for label, payload in zip(INPUTS, bundle, strict=True):
        path = directory / f"{label}.json"
        data = encoded(payload)
        path.write_bytes(data)
        pin = "0" * 64 if label == "basis" and bad_basis_pin else sha(data)
        args.extend((str(path), pin))
    result = subprocess.run(args, capture_output=True, timeout=5, check=False)
    (directory / "stdout.json").write_bytes(result.stdout)
    (directory / "stderr.log").write_bytes(result.stderr)
    if failure is not None:
        assert result.returncode == 2 and not result.stdout, directory.name
        assert failure in result.stderr.decode(), directory.name
        return {"exit": result.returncode, "error": result.stderr.decode().strip()}
    assert result.returncode == 0 and not result.stderr, result.stderr
    return {"exit": result.returncode, "audit": json.loads(result.stdout)}


def archive_rows(path, name):
    with tarfile.open(path) as archive:
        data = archive.extractfile(f"role-1/{name}").read()
    return [json.loads(line) for line in data.splitlines()]


def main():
    binary, out = (Path(value).resolve() for value in sys.argv[1:])
    out.mkdir(parents=True)
    archive = PRELOAD / "first.tar.gz"
    snapshots, = archive_rows(archive, "inputs.json")
    captures = archive_rows(archive, "captures.jsonl")
    profiles = archive_rows(archive, "profiles.jsonl")
    cases = snapshots["cases"]
    results = {}
    for mask, refresh in ((6, False), (6, True), (3, True)):
        capture, = (cell for cell in captures if cell["mask"] == mask and cell["preload"] == "available")
        original, = (row for row in profiles if row["mask"] == mask and row["preload"] == "available"
                     and row["extra"] == 1)
        original_request = snapshots["assigned"][0]
        captured = capture["sessions"]
        profile = original["audit"]["report"]["profile"]
        legacy = account_inputs(profile, cases, captured, [original_request])
        legacy_dir = out / f"legacy-{mask}-{int(refresh)}"
        legacy_dir.mkdir()
        legacy_run = audit(binary, legacy_dir, legacy)
        assert legacy_run.returncode == 0 and not legacy_run.stderr
        assert json.loads(legacy_run.stdout) == original["audit"]
        (legacy_dir / "stdout.json").write_text(legacy_run.stdout)

        preloaded_root, = (
            item["root"] for item in captured
            if item["arm"] == "candidate" and item["trace"]["finished"]["preloaded_checks"]
        )
        extras = [dict(original_request, root=preloaded_root)]
        if refresh:
            extras.append(dict(extras[0], id="prepare-refresh-1", kind="refresh",
                               operation="refresh-snapshot", outcome="delivered"))
        profile = f"root-basis-{mask:04b}-refresh-{int(refresh)}"
        policy, meter, allocation = account_inputs(profile, cases, captured, extras)
        capture_ref = sha(encoded(capture))
        basis = {
            "schema": "agentcottage.h1.root-proof-basis.v1",
            "profile": profile,
            "rows": [
                {
                    "arm": item["arm"],
                    "root": item["root"],
                    "proof_use_ref": f"{capture_ref}/candidate/{item['root']}",
                    "existing": {
                        "inventory_ref": f"public-fixture-inventory/{item['root']}",
                        "equivalent_access_ref": f"{capture_ref}/paired-inputs/{item['root']}",
                    },
                    "requests": [request["id"] for request in extras if request["root"] == item["root"]],
                }
                for item in captured
                if item["trace"]["finished"]["relied_on_proof"]
            ],
        }
        bundle = (policy, meter, allocation, basis)
        label = f"mask-{mask}-{'refresh' if refresh else 'acquire'}"
        positive = run(binary, out / label, bundle)
        report = positive["audit"]["report"]
        candidate = report["arms"]["candidate"]
        expected = original["candidate"] + int(refresh)
        assert (expected, report["arms"]["schedule_broadcast"]["standalone_contacts"]) == (
            19 if (mask, refresh) == (6, True) else 18, 26,
        )
        assert candidate["standalone_contacts"] == expected
        assert candidate["standalone_by_kind"]["acquire"] == 1
        assert candidate["standalone_by_kind"].get("refresh", 0) == int(refresh)
        assert report["candidate_contact_margin_met"] == (expected <= 18)
        assert report["physical_contacts"] == expected + 26
        results[label] = positive
        if (mask, refresh) == (6, False):
            missing = deepcopy(bundle)
            missing[3]["rows"].pop()
            results["missing_basis"] = run(binary, out / "missing-basis", missing, "missing root proof basis")
            wrong_root = deepcopy(bundle)
            wrong_root[3]["rows"][1]["requests"] = [extras[0]["id"]]
            results["wrong_root"] = run(binary, out / "wrong-root", wrong_root, "matching root")
            duplicate = deepcopy(bundle)
            duplicate[3]["rows"].append(duplicate[3]["rows"][0])
            results["duplicate_basis"] = run(binary, out / "duplicate-basis", duplicate, "duplicate root proof basis")
            no_inventory = deepcopy(bundle)
            no_inventory[3]["rows"][0]["existing"] = None
            results["timeout_only"] = run(binary, out / "timeout-only", no_inventory, "no authorized delivery")
            results["bad_pin"] = run(binary, out / "bad-pin", bundle, "pinned SHA-256", bad_basis_pin=True)
        if (mask, refresh) == (6, True):
            missing_refresh = deepcopy(bundle)
            missing_refresh[2]["rows"].remove(
                next(row for row in missing_refresh[2]["rows"] if row["request_id"] == "prepare-refresh-1")
            )
            results["unallocated_refresh"] = run(
                binary, out / "unallocated-refresh", missing_refresh, "missing allocation"
            )
    (out / "summary.json").write_bytes(encoded({
        "scope": "root_proof_basis_public_development",
        "source_archive_sha256": sha(archive.read_bytes()),
        "results": results,
    }))


if __name__ == "__main__":
    main()

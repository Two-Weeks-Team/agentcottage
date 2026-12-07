"""Reconcile public root basis claims against the retained synthetic captures."""

from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tarfile


INPUTS = ("policy", "meter", "allocation", "basis")
LABELS = {"mask-6-acquire": 6, "mask-6-refresh": 6, "mask-3-refresh": 3}


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def load(path):
    return json.loads(path.read_bytes())


def capture_index(archive_path):
    with tarfile.open(archive_path) as archive:
        lines = archive.extractfile("role-1/captures.jsonl").readlines()
    captures = {}
    for raw in lines:
        cell = json.loads(raw)
        if cell["preload"] == "available":
            captures[cell["mask"]] = (digest(raw), cell["sessions"])
    assert len(captures) == 16
    return captures


def link_capture(policy, basis, capture):
    capture_sha, sessions = capture
    by_key = {(row["arm"], row["root"]): row for row in policy["rows"]}
    bases = {(row["arm"], row["root"]): row for row in basis["rows"]}
    expected_keys = {(s["arm"], s["root"]) for s in sessions}
    assert len(by_key) == len(policy["rows"]) == len(sessions) == 24
    assert set(by_key) == expected_keys
    charges = Counter()
    proven = set()
    for session in sessions:
        arm, root = session["arm"], session["root"]
        trace = session["trace"]
        final = trace["finished"]
        row = by_key[arm, root]
        assert trace["exit"] == 0 and final["grant"] == "granted"
        assert final["source"] == session["oracle"]
        assert row["relied_on_proof"] == final["relied_on_proof"], "capture proof reliance mismatch"
        assert [event["endpoint"] for event in row["attempts"]] == [c["route"] for c in trace["contacts"]]
        charges[arm] += len(trace["contacts"])
        if final["relied_on_proof"]:
            evidence = bases[arm, root]
            assert evidence["proof_use_ref"] == f"{capture_sha}/{arm}/{root}", "unresolved proof use reference"
            assert evidence["existing"]["inventory_ref"] == f"public-fixture-inventory/{root}"
            assert evidence["existing"]["equivalent_access_ref"] == f"{capture_sha}/paired-inputs/{root}"
            proven.add((arm, root))
    assert len(bases) == len(basis["rows"]) and set(bases) == proven
    return charges, len(proven)


def recount(case_dir, capture):
    policy, meter, allocation, basis = [load(case_dir / f"{name}.json") for name in INPUTS]
    schedule, proof_roots = link_capture(policy, basis, capture)
    amounts = load(case_dir / "stdout.json")["report"]
    beneficiaries = {row["request_id"]: row["beneficiaries"] for row in allocation["rows"]}
    events = {item["id"]: item for item in meter["requests"]}
    assert len(events) == len(meter["requests"]) == len(beneficiaries) == len(allocation["rows"])
    assert set(events) == set(beneficiaries)
    roots = {(entry["arm"], entry["root"]) for entry in basis["rows"]}
    prep = Counter()
    prep_kinds = Counter()
    for event in events.values():
        if event["kind"] == "schedule":
            continue
        assert event["phase"] == "before_episode"
        assert (event["payer"], event["root"]) in roots
        assert beneficiaries[event["id"]] == [event["payer"]]
        prep[event["payer"]] += 1
        prep_kinds[f"{event['kind']}/{event['outcome']}"] += 1
    actual = schedule + prep
    assert actual["schedule_broadcast"] == 26
    for arm, count in actual.items():
        result = amounts["arms"][arm]
        assert result["standalone_contacts"] == count
        assert result["standalone_pre_episode_contacts"] == prep[arm]
        assert result["standalone_by_kind"]["schedule"] == schedule[arm]
    assert amounts["physical_contacts"] == sum(actual.values())
    gate = 10 * actual["candidate"] <= 7 * actual["schedule_broadcast"]
    assert amounts["candidate_contact_margin_met"] == gate
    return {"schedule": schedule, "assigned_preparation": prep, "preparation_kinds": prep_kinds,
            "charged": actual, "physical": sum(actual.values()), "proof_roots": proof_roots, "gate": gate}


def run_probe(binary, target, bundle):
    target.mkdir()
    command = [str(binary), "audit-h1-root-proof-ledger-development"]
    for name, obj in zip(INPUTS, bundle, strict=True):
        path = target / f"{name}.json"
        raw = (json.dumps(obj, separators=(",", ":")) + "\n").encode()
        path.write_bytes(raw)
        command.extend((str(path), digest(raw)))
    run = subprocess.run(command, capture_output=True, timeout=5, check=False)
    (target / "stdout.json").write_bytes(run.stdout)
    (target / "stderr.log").write_bytes(run.stderr)
    return run


def check_limits(binary, ref, capture, out):
    def inputs():
        return [load(ref / f"{name}.json") for name in INPUTS]

    probes = {}
    for name, reason in (("unresolved-reference", "unresolved proof use reference"),
                         ("suppressed-reliance", "capture proof reliance mismatch")):
        policy, meter, allocation, basis = inputs()
        first = basis["rows"][0]
        if name == "unresolved-reference":
            first["proof_use_ref"] = "unresolved-public-development-reference"
        else:
            row, = [r for r in policy["rows"] if (r["arm"], r["root"]) == (first["arm"], first["root"])]
            row["relied_on_proof"] = False
            basis["rows"].remove(first)
        result = run_probe(binary, out / name, (policy, meter, allocation, basis))
        assert result.returncode == 0 and not result.stderr
        assert json.loads(result.stdout)["report"] == load(ref / "stdout.json")["report"]
        try:
            link_capture(policy, basis, capture)
        except AssertionError as rejected:
            assert str(rejected) == reason
        else:
            raise AssertionError(f"missed the capture inconsistency for {name}")
        probes[name] = {"cli_exit": 0, "capture_admission": "rejected", "reason": reason}

    policy, meter, allocation, basis = inputs()
    for item in meter["requests"]:
        if item["kind"] == "refresh":
            item["authorization"] = "denied"
    basis["rows"][0]["existing"] = None
    result = run_probe(binary, out / "denied-refresh-without-inventory", (policy, meter, allocation, basis))
    assert result.returncode == 2 and not result.stdout
    assert b"no authorized delivery or existing inventory" in result.stderr
    probes["denied_refresh_without_inventory"] = {"cli_exit": 2, "stdout_bytes": 0,
                                                  "stderr": result.stderr.decode().strip()}
    return probes


if __name__ == "__main__":
    binary, reference, preload_archive, output = map(Path, sys.argv[1:])
    capture_by_mask = capture_index(preload_archive)
    summary = {name: recount(reference / name, capture_by_mask[mask]) for name, mask in LABELS.items()}
    output.mkdir()
    summary["scope_limits"] = check_limits(binary, reference / "mask-6-refresh", capture_by_mask[6], output)
    print(json.dumps(summary, indent=2, sort_keys=True))

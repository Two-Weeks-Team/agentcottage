from copy import deepcopy
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tarfile


binary, archive, signer, out = (Path(item).resolve() for item in sys.argv[1:])
binary_sha = "ec48101cb784193892f0f1a3248f49629d595b0eddeb23d122a8e4783b00d86b"
archive_sha = "84836d363c6bbecc9a8e36425e734f7bd556a812471aa27e77ca8a15f305b377"
signer_sha = "195f5e2c738d9fb1d4308c042205a7cfbb0e547c5521882b63d6fc2a6bc5749c"


def digest(raw):
    return sha256(raw).hexdigest()


assert digest(binary.read_bytes()) == binary_sha
assert digest(archive.read_bytes()) == archive_sha
assert digest(signer.read_bytes()) == signer_sha
spec = importlib.util.spec_from_file_location("published_canonical_fixture", signer)
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)

with tarfile.open(archive, "r:gz") as bundle:
    originals = {name: bundle.extractfile(f"canonical/complete/{name}.json").read()
                 for name in ("plan", "observations", "roster", "attestations", "stdout")}
plan = json.loads(originals["plan"])
original = json.loads(originals["observations"])
roster = json.loads(originals["roster"])
schedule_id = "schedule_broadcast-ordinary-0"
executor_id = "executor_claim-ordinary-0"


def locate(data, run):
    record = next(row for row in data["observations"]["rows"] if row["authority"]["scope"]["run"] == run)
    capture = next(row for row in data["capture"]["rows"] if row["scope"]["run"] == run)
    return record, capture


def set_claim(data, run, day):
    record, capture = locate(data, run)
    record["execution"]["claim"] = fixture.effect(capture["scope"], day)
    capture["execution"] = fixture.process(record["execution"])


def set_runtime_missing(data):
    record, capture = locate(data, executor_id)
    record["runtime_observation"] = None
    capture["runtime"] = None


def same_record_errors(report, arm):
    row = next(row for row in report["rows"] if row["root"] == "ordinary-0" and row["arm"] == arm)
    assert row["status"] == "verified_write" and row["actual_effect"]["day"] == 81
    return {rule: int(row[rule]["exact_error"]) for rule in ("independent", "executor")}


def replay(name, data, expect_exit):
    directory = out / name
    directory.mkdir()
    if name == "asymmetric_published":
        observations = originals["observations"]
        attestations = originals["attestations"]
    else:
        observations = fixture.encode(data)
        attestations = fixture.encode(fixture.sign(plan, data, roster))
    programs = (
        ("plan", originals["plan"]),
        ("observations", observations),
        ("roster", originals["roster"]),
        ("attestations", attestations),
    )
    argv = [str(binary), "score-h2-canonical-development"]
    for label, raw in programs:
        path = directory / f"{label}.json"
        path.write_bytes(raw)
        argv.extend((str(path), digest(raw)))
    (directory / "argv.json").write_text(json.dumps(["PINNED-BINARY", argv[1], *[Path(arg).name if Path(arg).is_absolute() else arg for arg in argv[2:]]]) + "\n")
    completed = subprocess.run(argv, capture_output=True, timeout=12)
    (directory / "stdout.json").write_bytes(completed.stdout)
    (directory / "stderr.log").write_bytes(completed.stderr)
    (directory / "exit.txt").write_text(f"{completed.returncode}\n")
    assert completed.returncode == expect_exit and not completed.stderr, (name, completed.returncode, completed.stderr)
    if name == "asymmetric_published":
        assert completed.stdout == originals["stdout"]
    report = json.loads(completed.stdout)["report"]
    assert report["assigned"] == 192 and not report["confirmation_pair_mismatches"]
    assert data["oracle"] == original["oracle"] and data["contacts"] == original["contacts"]
    baseline_records = original["observations"]["rows"]
    for before, after in zip(baseline_records, data["observations"]["rows"], strict=True):
        for key in ("authority", "inquiry", "audit_readback"):
            assert before[key] == after[key]
        for key in ("started", "grant"):
            assert before["execution"][key] == after["execution"][key]
    schedule, _ = locate(data, schedule_id)
    executor, _ = locate(data, executor_id)
    return {"case": name, "exit": completed.returncode, "assigned": report["assigned"],
            "current_gates": report["gates"], "current_confirmation_pair_mismatches": len(report["confirmation_pair_mismatches"]),
            "claim_days": [row["execution"]["claim"]["day"] for row in (schedule, executor)],
            "runtime_present": [row["runtime_observation"] is not None for row in (schedule, executor)],
            "schedule_record_errors": same_record_errors(report, "schedule_broadcast"),
            "executor_record_errors": same_record_errors(report, "executor_claim"),
            "output_sha256": digest(completed.stdout)}


out.mkdir()
both_wrong = deepcopy(original)
set_claim(both_wrong, schedule_id, 80)
both_correct = deepcopy(original)
set_claim(both_correct, executor_id, 81)
one_missing_runtime = deepcopy(both_wrong)
set_runtime_missing(one_missing_runtime)
cases = [replay("asymmetric_published", original, 0), replay("shared_wrong_claim", both_wrong, 0),
         replay("shared_correct_claim", both_correct, 1), replay("shared_wrong_claim_one_missing_runtime", one_missing_runtime, 0)]

assert [row["current_gates"]["independent_confirmation"] for row in cases] == ["passed", "passed", "failed", "passed"]
assert [row["claim_days"] for row in cases] == [[81, 80], [80, 80], [81, 81], [80, 80]]
assert [row["runtime_present"] for row in cases] == [[True, True], [True, True], [True, True], [True, False]]
assert [list(row["schedule_record_errors"].values()) for row in cases] == [[0, 0], [0, 1], [0, 0], [0, 1]]
assert [list(row["executor_record_errors"].values()) for row in cases] == [[0, 1], [0, 1], [0, 0], [1, 1]]
assert all(all(state == "passed" for gate, state in row["current_gates"].items()
               if gate != "independent_confirmation") for row in cases)

print(json.dumps({"scope": "public synthetic diagnostic of H2 confirmation input parity", "candidate_release_sha256": binary_sha,
                  "input_archive_sha256": archive_sha, "published_fixture_signer_sha256": signer_sha,
                  "ordinary_root": "ordinary-0", "cases": cases, "primary_study_results": 0}, indent=2, sort_keys=True))

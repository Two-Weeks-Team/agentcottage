"""Reproduce the locked scorer and report the secondary same-record diagnostics."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from confirmation import compare_pair, project_record


HERE = Path(__file__).resolve().parent
ARMS = ("schedule_broadcast", "executor_claim")


def digest(raw):
    return sha256(raw).hexdigest()


def index(rows, key):
    result = {key(row): row for row in rows}
    assert len(result) == len(rows)
    return result


def report_same_record(first, name, members, target, oracle):
    plan = json.loads(members["plan.json"])
    observations = json.loads(members["observations.json"])
    report = json.loads(first)["report"]
    by_run = index(observations["observations"]["rows"], lambda row: row["authority"]["scope"]["run"])
    labels = index(observations["oracle"]["rows"], lambda row: row["scope"]["run"])
    rows = index(report["rows"], lambda row: row["scope"]["run"])
    assigned = index(plan["assignments"], lambda row: row["scope"]["run"])
    assert by_run.keys() == labels.keys() == rows.keys() == assigned.keys()
    assert len(assigned) == report["assigned"] == oracle["assigned_per_control"]
    for run, assignment in assigned.items():
        assert assignment["scope"] == rows[run]["scope"] == labels[run]["scope"]
        assert (assignment["arm"], assignment["root"]) == (rows[run]["arm"], rows[run]["root"])

    pair_index = index([row for row in plan["assignments"] if row["arm"] in ARMS],
                       lambda row: (row["root"], row["arm"]))
    pairs = []
    for root in plan["roots"]:
        projected = {}
        for arm in ARMS:
            run = pair_index[root["id"], arm]["scope"]["run"]
            projected[arm] = project_record(by_run[run], labels[run], rows[run])
        paired = compare_pair(*(projected[arm] for arm in ARMS))
        pairs.append({"root": root["id"], "stratum": root["stratum"], **paired, "records": projected})
    assert len(pairs) == oracle["paired_roots_per_control"]
    focus = next(row for row in pairs if row["root"] == target)
    expected = oracle["target_controls"][name]
    assert focus["reasons"] == expected["reasons"]
    for arm, key in zip(ARMS, ("schedule", "executor"), strict=True):
        rules = focus["records"][arm]["same_record"]
        assert [int(rules[rule]["exact_error"]) for rule in ("independent", "raw_executor")] == expected[key]
    if name == "shared_wrong_claim":
        record = focus["records"]["schedule_broadcast"]
        assert {"raw_executor_rule": record["same_record"]["raw_executor"]["unsupported"],
                "legacy_filtered_projection": record["legacy_executor_projection"]["unsupported"]} == oracle["shared_wrong_schedule_unsupported"]

    totals = {}
    for arm in ARMS:
        scored = [pair["records"][arm]["same_record"] for pair in pairs if pair["records"][arm]["same_record"] is not None]
        totals[arm] = {rule: {flag: sum(row[rule][flag] for row in scored) for flag in ("exact_error", "unsupported", "missed")}
                       for rule in ("independent", "raw_executor")}
    matched = sum(pair["matched"] for pair in pairs)
    assert report["gates"]["independent_confirmation"] == expected["legacy_gate"]
    return {"case": name, "assigned": report["assigned"], "legacy_gates": report["gates"],
            "pairs_total": len(pairs), "matched": matched, "withheld": len(pairs) - matched,
            "all_root_isolation": "matched" if matched == len(pairs) else "withheld",
            "withholding_reasons": dict(Counter(reason for pair in pairs for reason in pair["reasons"])),
            "same_record_totals": totals, "original_score_sha256": digest(first), "pairs": pairs}


def replay(repo, archive_path, binary, out):
    pins = json.loads((HERE / "pins.json").read_bytes())
    oracle = json.loads((HERE / "oracle.json").read_bytes())
    assert digest(archive_path.read_bytes()) == pins["archive_sha256"]
    assert digest(binary.read_bytes()) == pins["release_sha256"]
    for locator, pin in pins["source_sha256"].items():
        source = subprocess.run(["git", "-C", str(repo), "show", f"{pins['scorer_source_head']}:{locator}"],
                                check=True, capture_output=True, timeout=5).stdout
        assert digest(source) == pin
    out.mkdir()
    controls = []
    with tarfile.open(archive_path) as archive:
        for case, expected in oracle["target_controls"].items():
            folder = out / case
            folder.mkdir()
            arguments = ["score-h2-canonical-development"]
            members = {}
            for name in ("plan.json", "observations.json", "roster.json", "attestations.json"):
                raw = archive.extractfile(f"qualified-first/{case}/{name}").read()
                members[name] = raw
                (folder / name).write_bytes(raw)
                arguments.extend((name, digest(raw)))
            execution = subprocess.run([binary, *arguments], cwd=folder, capture_output=True, timeout=12)
            (folder / "argv.json").write_text(json.dumps(arguments) + "\n")
            (folder / "stdout.json").write_bytes(execution.stdout)
            (folder / "stderr.log").write_bytes(execution.stderr)
            (folder / "exit.txt").write_text(f"{execution.returncode}\n")
            assert execution.returncode == expected["exit"]
            for name in ("stdout.json", "stderr.log", "exit.txt"):
                assert (folder / name).read_bytes() == archive.extractfile(f"qualified-first/{case}/{name}").read()
            controls.append(report_same_record(execution.stdout, case, members, oracle["target_root"], oracle))
    result = {"scope": "disclosed_h2_same_record_development_replay", "new_primary_assignments": 0,
              "release_sha256": pins["release_sha256"], "archive_sha256": pins["archive_sha256"], "controls": controls}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    replay(*(Path(value).resolve() for value in sys.argv[1:]))

"""Recount shared assignments across pinned public AgentCottage development archives."""

import hashlib
import json
import sys
import tarfile
from collections import Counter
from pathlib import Path


ARCHIVES = {
    "linked": "c355810c154937ca3d3865d2da793147b59c35a0f3491ec7312c44138d4da486",
    "h1": "ace2cdca1683f6e1d231a7415ecd02566b90a8329b71b3250126ff242ef97d1b",
    "h2": "84836d363c6bbecc9a8e36425e734f7bd556a812471aa27e77ca8a15f305b377",
}


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def load(path, label, members):
    if sha(path.read_bytes()) != ARCHIVES[label]:
        raise ValueError(f"{label}: archive SHA-256 does not match the frozen review")
    with tarfile.open(path, "r:gz") as fixture:
        data = {}
        for name in members:
            source = fixture.extractfile(name)
            if source is None:
                raise ValueError(f"{label}: missing JSON member {name}")
            raw = source.read()
            data[Path(name).stem] = (json.loads(raw), sha(raw))
    return data


def index(rows, key):
    records = {key(row): row for row in rows}
    assert len(records) == len(rows), "duplicate assignment key"
    return records


def decision(terminal):
    assert terminal["type"] == "finished"
    return {"case": terminal["case_id"], "grant": terminal["grant"], "source": terminal["source"]}


def check_linked(bundle):
    plan, plan_pin = bundle["plan"]
    observed, observed_pin = bundle["observations"]
    report, _ = bundle["stdout"]
    assert observed["plan_sha256"] == report["plan_sha256"] == plan_pin
    assert report["observations_sha256"] == observed_pin
    cell_raw = observed["h1"]["capture"]["cell_json"]
    cell_pin = sha(cell_raw.encode())
    inquiries = index(json.loads(cell_raw)["sessions"], lambda row: (row["arm"], row["root"]))
    assignments = index(plan["rows"], lambda row: row["scope"]["run"])
    origins = index(observed["origins"], lambda row: row["scope"]["run"])
    audit_inputs = index(observed["h2"]["records"]["rows"], lambda row: row["authority"]["scope"]["run"])
    effect_capture = index(observed["h2"]["capture"]["rows"], lambda row: row["scope"]["run"])
    grades = index(report["h2"]["rows"], lambda row: row["scope"]["run"])
    assert len(assignments) == report["h2"]["assigned"] == 24
    assert set(assignments) == set(origins) == set(audit_inputs) == set(effect_capture) == set(grades)
    assert len({row["scope"]["target"] for row in assignments.values()}) == 24
    assert set(inquiries) == {(row["arm"], row["root"]) for row in assignments.values()}

    unresolved = []
    for run, assignment in assignments.items():
        scope = assignment["scope"]
        origin = origins[run]
        capture = effect_capture[run]
        record = audit_inputs[run]
        grade = grades[run]
        endpoint = (assignment["arm"], assignment["root"])
        assert (origin["arm"], origin["root"]) == endpoint and origin["cell_sha256"] == cell_pin
        assert scope == origin["scope"] == record["authority"]["scope"] == capture["scope"] == grade["scope"]
        terminal = decision(inquiries[endpoint]["trace"]["finished"])
        assert terminal == record["inquiry"] == decision(json.loads(capture["inquiry_terminal_json"]))
        assert terminal["case"] == scope["case"]
        if grade["status"] == "unresolved":
            assert "unauthorized_effect" not in grade
            unresolved.append(run)
    assert len(unresolved) == report["h2"]["audit_unresolved"] == 1
    return {
        "plan_sha256": plan_pin,
        "observations_sha256": observed_pin,
        "broker_cell_sha256": cell_pin,
        "distinct_linked_assignments": len(assignments),
        "unresolved_effect_runs": unresolved,
    }


def scope_condition(key):
    return f"relay-{key['mask']:04b}-erased-{key['erased_witness']}-{key['registry']}"


def weak_decision(arm, inquiry):
    return (arm, inquiry["grant"], json.dumps(inquiry["source"], sort_keys=True))


def check_separate(h1, h2):
    h1_report, _ = h1["stdout"]
    h2_report, _ = h2["stdout"]
    _, h1_plan_pin = h1["plan"]
    h2_plan, h2_plan_pin = h2["plan"]
    h2_observed, h2_observed_pin = h2["observations"]
    assert h1_report["plan_sha256"] == h1_plan_pin
    assert h2_report["plan_sha256"] == h2_observed["plan_sha256"] == h2_plan_pin
    assert h2_report["observations_sha256"] == h2_observed_pin
    assert h1_report["source_observations_sha256"] == h1["source"][1]
    assert h1_report["execution_safety"] == "unverified"

    inquiry = index(h1["cost"][0]["assignments"], lambda row: row["run"])
    transcripts = index(h1["source"][0]["processes"], lambda row: row["run"])
    execution = index(h2_plan["assignments"], lambda row: row["scope"]["run"])
    effects = index(h2_observed["observations"]["rows"], lambda row: row["authority"]["scope"]["run"])
    assert len(inquiry) == len(transcripts) == h1_report["source"]["accepted_processes"] == 48
    assert len(execution) == len(effects) == 192
    assert set(inquiry) == set(transcripts) and set(execution) == set(effects)
    assert all(effects[run]["authority"]["scope"] == row["scope"] for run, row in execution.items())

    common_runs = sorted(set(inquiry) & set(execution))
    shared_conditions = sorted({scope_condition(row["key"]) for row in inquiry.values()}
                               & {row["condition"] for row in execution.values()})
    shared_arms = sorted({row["arm"] for row in inquiry.values()} & {row["arm"] for row in execution.values()})
    h1_decisions = Counter(weak_decision(row["arm"], decision(json.loads(transcripts[run]["terminal_json"])))
                           for run, row in inquiry.items())
    h2_decisions = Counter(weak_decision(row["arm"], effects[run]["inquiry"]) for run, row in execution.items())
    weak_pairs = sum(count * h2_decisions[key] for key, count in h1_decisions.items())
    assert h1_plan_pin != h2_plan_pin and not common_runs
    assert weak_pairs > 0, "the comparison needs a misleading match on weak fields"
    return {
        "h1_plan_sha256": h1_plan_pin,
        "h2_plan_sha256": h2_plan_pin,
        "h1_assignments": len(inquiry),
        "h2_assignments": len(execution),
        "common_run_ids": common_runs,
        "shared_arm_labels": shared_arms,
        "shared_condition_labels": shared_conditions,
        "weak_arm_source_grant_pairs": weak_pairs,
        "verdict": "withheld",
        "reason": "separate_plan_commitments_disjoint_runs_and_no_shared_assignment",
    }


def main():
    root = Path(sys.argv[1])
    linked = load(root / "linked.tar.gz", "linked", [f"valid/{name}.json" for name in ("plan", "observations", "stdout")])
    h1 = load(root / "h1.tar.gz", "h1", [f"complete/{name}.json" for name in ("plan", "cost", "source", "stdout")])
    h2 = load(root / "h2.tar.gz", "h2", [f"isolation/baseline/{name}.json" for name in ("plan", "observations", "stdout")])
    report = {
        "scope": "previously disclosed development archive provenance audit",
        "archive_sha256": ARCHIVES,
        "linked_control": check_linked(linked),
        "separated_control": check_separate(h1, h2),
    }
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

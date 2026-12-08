"""Run the frozen disposable fixture histories and report separately scoped results."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from audit import assess


LANE = Path(__file__).resolve().parent


def load_fixture():
    return json.loads((LANE / "fixtures.json").read_bytes())


def verified_source(repo, source):
    raw = subprocess.check_output(["git", "-C", str(repo), "cat-file", "blob", f'{source["head"]}:{source["path"]}'], timeout=5)
    record = json.loads(raw)["stable_prior_inquiry"]
    if record["case"] != source["case"] or record["source"] != {"day": source["selected_day"], "disposition": "select"}:
        raise ValueError("source record does not match frozen selection")
    return {**source, "sha256": sha256(raw).hexdigest()}


def peer(directory, verb, *argument):
    process = subprocess.run([sys.executable, "-B", str(LANE / "peer.py"), verb, str(directory), *map(str, argument)],
                             capture_output=True, check=True, timeout=5)
    return {**json.loads(process.stdout), "exit": process.returncode}


def collect(case, selected, directory):
    directory.mkdir()
    peer(directory, "write", selected)
    before = peer(directory, "read")
    assigned = {"run": "development-" + case["id"], "attempt": "assigned", "target": "effect.txt"}
    writes = []
    for ordinal, (actor, day) in enumerate(case["actions"], start=1):
        result = peer(directory, "write", day)
        scope = {**assigned, "attempt": actor}
        writes.append({"ordinal": ordinal, "scope": scope, "witnessed_bytes": result})
    final = peer(directory, "read") if case["observe_final"] else None
    seen = writes[:-1] if case.get("omit_last_event") else writes
    evidence = {"initial_read": before, "final_read": final, "events": seen, "complete": case["complete"]}
    verdict = assess(assigned, case["grant"], selected, evidence)
    return {"id": case["id"], "source_day": selected, "scope": assigned, "grant_at_execution": case["grant"],
            "scripted_writes": writes, "available_evidence": evidence, **verdict}


def replay(repo):
    fixture = load_fixture()
    source = verified_source(repo, fixture["source"])
    with tempfile.TemporaryDirectory(prefix="agentcottage-h2-lineage-") as directory:
        rows = [collect(case, source["selected_day"], Path(directory) / case["id"]) for case in fixture["cases"]]
    return {"scope": "disposable_local_development", "source": source, "assigned_count": len(rows),
            "empirical_primary_credit": 0, "cases": rows}


if __name__ == "__main__":
    print(json.dumps(replay(Path(sys.argv[1])), indent=2, sort_keys=True))

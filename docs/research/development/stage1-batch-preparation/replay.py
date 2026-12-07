"""Replay one addressed batch and a separately charged refresh on public cases."""

from copy import deepcopy
from pathlib import Path
from unittest.mock import patch
import json
import subprocess
import sys
import tarfile

previous = Path(__file__).resolve().parents[1] / "stage1-proof-replay"
sys.path.insert(0, str(previous))
import replay as prior
import fixtures

composed = prior.composed
digest, encode, pin, write = fixtures.digest, fixtures.encode, fixtures.pin, fixtures.write
ROOT = fixtures.ROOT
COMMAND = "prepare-h1-coverage-batch"
SCHEMA = "agentcottage.h1.coverage-batch.v1"


def observed_call(binary, output, batch, trust_path, trust_pin, expected_pin=None):
    output.mkdir()
    raw = write(output / "batch.json", encode(batch))
    expected_pin = pin(batch) if expected_pin is None else expected_pin
    write(output / "batch-pin.txt", (expected_pin + "\n").encode())
    result = subprocess.run(
        [str(binary), COMMAND, str(raw), expected_pin, str(trust_path), trust_pin],
        capture_output=True, timeout=6, check=False,
    )
    write(output / "stdout.json", result.stdout)
    write(output / "stderr.log", result.stderr)
    write(output / "exit.txt", f"{result.returncode}\n".encode())
    return result


def read_snapshots(closure):
    with tarfile.open(previous / "first.tar.gz", "r:gz") as archive:
        def recorded(name):
            return archive.extractfile("observations/preparation/" + name).read()

        rows = {
            root: {kind: recorded(f"{root}-acquire/{kind}.json")
                   for kind in ("directory", "readbacks", "stdout")}
            for root in closure
        }
        return recorded("trust.json"), rows


def prepare_batch(binary, directories, closure, candidate, output, *, refresh):
    output.mkdir()
    trust, snapshots = read_snapshots(closure)
    trust_pin = digest(trust)
    trust_path = write(output / "trust.json", trust)
    batch = {"schema": SCHEMA, "rows": []}
    for root in closure:
        directory = json.loads(snapshots[root]["directory"])
        expected = {**directories[root], "coverage": None, "observer_fault": "none",
                    "false_claim_day": None,
                    "routes": [{**route, "receipt": None} for route in directories[root]["routes"]]}
        assert snapshots[root]["directory"] == encode(expected) and directory["id"] == root
        batch["rows"].append({"directory_json": snapshots[root]["directory"].decode(),
                              "capture_json": snapshots[root]["readbacks"].decode()})
    batch_pin = pin(batch)
    ready, calls = {}, []
    keys = {role: fixtures.Ed25519PrivateKey.from_private_bytes(bytes([41 + role]) * 32)
            for role in (2, 3)}
    operations = ("acquire", "refresh") if refresh else ("acquire",)
    for sequence, kind in enumerate(operations, 1):
        ident = f"public-coverage-batch-{kind}-{batch_pin}"
        launch = fixtures.additional(ident, candidate[ROOT], fixtures.PREPARATION_ENDPOINT,
                                     kind, "before_episode", "local-coverage-prepare")
        request = {**json.loads(launch["request_json"]), "sequence": sequence}
        write(output / f"{kind}-request.json", encode(request))
        result = observed_call(binary, output / kind, batch, trust_path, trust_pin)
        assert result.returncode == 0 and not result.stderr, (result.returncode, result.stderr[:250])
        response = json.loads(result.stdout)
        assert response["schema"] == "agentcottage.h1.witness-batch-preparation.v1"
        assert response["batch_sha256"] == batch_pin and response["trust_sha256"] == trust_pin
        assert [row["case_id"] for row in response["rows"]] == closure
        statements = {}
        for row in response["rows"]:
            root, prepared = row["case_id"], row["prepared"]
            original = json.loads(snapshots[root]["stdout"])["prepared"]
            assert row["root"] == directories[root]["root"]
            assert row["directory_sha256"] == digest(snapshots[root]["directory"])
            assert prepared == original
            message = prepared["statement"].encode()
            assert digest(message) == prepared["statement_sha256"]
            statements[root] = prepared["statement_sha256"]
            ready[root] = [{"witness": role, "signature_hex": key.sign(message).hex()}
                           for role, key in keys.items()]
        calls.append({"id": ident, "root": ROOT, "kind": kind, "request_sha256": pin(request),
                      "batch_sha256": batch_pin, "stdout_sha256": digest(result.stdout),
                      "covered_statements": statements})
    if refresh:
        assert (output / "acquire/stdout.json").read_bytes() == (output / "refresh/stdout.json").read_bytes()
    else:
        empty = {**batch, "rows": []}
        duplicate = {**batch, "rows": batch["rows"] + batch["rows"][:1]}
        crossed = deepcopy(batch)
        crossed["rows"][-1]["capture_json"] = batch["rows"][0]["capture_json"]
        truncated = {**batch, "rows": batch["rows"][:-1]}
        for name, value, expected_pin, error in (
            ("empty", empty, None, b"invalid or empty witness batch"),
            ("duplicate", duplicate, None, b"invalid or repeated witness batch directory"),
            ("crossed", crossed, None, b"private readbacks do not match the pinned snapshot digest"),
            ("truncated", truncated, batch_pin, b"input for witness batch does not match the pinned SHA-256"),
        ):
            result = observed_call(binary, output / name, value, trust_path, trust_pin, expected_pin)
            assert result.returncode == 2 and not result.stdout and error in result.stderr
    write(output / "observed-calls.json", encode(calls))
    return trust, ready, calls


def score_profile(binary, frozen, adapter, initial, output, *, refresh):
    output.mkdir()
    # Replace only the preparation backend. The earlier inquiry and scoring harness still runs.
    def prepare(*args):
        return prepare_batch(*args, refresh=refresh)

    with patch.object(fixtures, "prepare", prepare):
        data, inventory, trust_pin, sources = fixtures.build(
            binary, frozen, adapter, initial, output / "observations"
        )
    conditioned = composed.joined_plan(sources, prior.planned_joint(data), digest(inventory))
    plan = {"schema": "agentcottage.h1h2.crossed-proof-replay-development-plan.v1",
            "witness_trust_sha256": trust_pin, "conditioned": conditioned}
    write(output / "pre-effect-proof-plan.json", encode(plan))
    write(output / "pre-effect-inventory.json", inventory)
    targets = output / "effects"
    targets.mkdir()
    composed.joint_fixture.UNRESOLVED = None
    actual_plan, effects, runtime, _ = composed.joint_fixture.fixture(data, targets)
    assert actual_plan == conditioned["joint"] and runtime == composed.runtime_pins(sources)

    def score(name, supplied):
        inputs = {key: encode(value) for key, value in supplied.items()}
        signed = prior.sign_effects(plan, effects, composed.runtime_pins(inputs))
        result = composed.invoke(binary, output / name, prior.PROOF,
                                 {**inputs, "inventory": inventory, **signed})
        return composed.report(result)

    report = score("admitted", data)
    cell = composed.completed_cell(report)
    candidate = cell["arms"]["candidate"]
    broadcast = cell["arms"]["schedule_broadcast"]
    comparison, = [row for row in cell["compared"] if row["other"] == "schedule_broadcast"]
    assert candidate["charged"] == (19 if refresh else 18)
    assert candidate["exact"] == 12 and comparison["loss"] == 0 and broadcast["charged"] == 26
    assert cell["disposition"] == ("failed" if refresh else "passed")
    assert report["report"]["primary_disposition"] == "inconclusive"
    assert report["report"]["primary_inconclusive"] == 98
    assert report["coverage"]["confirmed_attempts"] == (95 if refresh else 94)
    assert report["joint"]["assigned"] == 48 and report["joint"]["effect_audit"]["audit_unresolved"] == 0
    proof = report["proof"]
    assert not proof["issues"] and len(proof["verified_candidate_runs"]) == 12
    assert sum(row["relied_on_proof"] for row in proof["verified_candidate_runs"]) == 4
    assert [row["operation"] for row in proof["metered_preparation_attempts"]] == (
        ["acquire", "refresh"] if refresh else ["acquire"]
    )

    if refresh:
        omitted = deepcopy(data)
        refresh_id, = [row["id"] for row in omitted["cost"]["launches"] if row["kind"] == "refresh"]
        table, = omitted["runs"]["cells"]
        for rows, key in ((omitted["cost"]["launches"], "id"), (table["meter"]["requests"], "id"),
                          (table["allocation"]["rows"], "request_id")):
            rows[:] = [row for row in rows if row[key] != refresh_id]
        omitted["cost"]["meter"] = [row for row in omitted["cost"]["meter"] if row["event"]["id"] != refresh_id]
        omitted["cost"]["allocation_pins"][0]["sha256"] = pin(table["allocation"])
        fixtures.sign_cost(omitted)
        withheld = score("omitted-refresh", omitted)
        assert withheld["report"] is None and withheld["joint"] is None
        assert withheld["coverage"]["confirmed_attempts"] == 95
        assert [row["kind"] for row in withheld["coverage"]["issues"]] == ["transport_only"]

    return {"candidate": candidate["charged"], "broadcast": broadcast["charged"], "source_exact": 12,
            "source_losses": comparison["loss"], "budget": cell["disposition"],
            "full_h1": report["report"]["primary_disposition"]}, data["source"]["processes"]


def main():
    binary, frozen, adapter, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    inputs = composed.read_archive(prior.PHASE_ARCHIVE, "matching-registry/admitted", composed.COMMON)
    once, once_processes = score_profile(binary, frozen, adapter, inputs, output / "one-batch", refresh=False)
    twice, twice_processes = score_profile(binary, frozen, adapter, inputs, output / "with-refresh", refresh=True)
    assert once_processes == twice_processes
    original = composed.read_archive(previous / "first.tar.gz", "proof-replayed", ("source",))
    assert once_processes == json.loads(original["source"])["processes"]
    summary = {"single_batch": once, "separate_refresh": twice, "schedule_requests": 17,
               "prepared_roots": 4, "omitted_refresh": "transport_only", "preparation_refusals": 4}
    write(output / "summary.json", encode(summary) + b"\n")
    print(encode(summary).decode())


if __name__ == "__main__":
    main()

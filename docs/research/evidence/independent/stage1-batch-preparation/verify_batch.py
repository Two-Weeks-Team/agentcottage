"""Independently reconcile disclosed batch requests, output and common score."""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

BATCH_ARCHIVE_PIN = "a8958651299ed83740f37357b4a9a17bda6961f66430f9154d816c12ec026b29"
PRIOR_ARCHIVE_PIN = "481373a6fe971bb1c84dd1fd5cb4394a42832944fe864f3441c55879ac4ca774"
CLOSURE_CASES = tuple(f"public-closure-{index}" for index in range(4))
FIXTURES = ("one-batch", "with-refresh")


def digest(raw):
    return sha256(raw).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def open_pinned(path, pin):
    raw = path.read_bytes()
    if digest(raw) != pin:
        raise SystemExit("disclosed archive differs from its pinned bytes")
    return tarfile.open(fileobj=BytesIO(raw), mode="r:gz")


def member(archive, path):
    return archive.extractfile(path).read()


def load(archive, path):
    return json.loads(member(archive, path))


def verify_transport(archive, prefix):
    scope_raw = member(archive, f"{prefix}/scope.json")
    scope = json.loads(scope_raw)
    plan_pin = digest(member(archive, f"{prefix}/plan.json"))
    roster_pin = digest(member(archive, f"{prefix}/roster.json"))
    assert scope["plan_sha256"] == plan_pin and scope["cost_roster_sha256"] == roster_pin
    key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(scope["observer"]["public_key_hex"]))
    attempts = {}
    streams = load(archive, f"{prefix}/observations.json")["streams"]
    assert {signed["stream"]["channel"] for signed in streams} == {"registry", "route"}
    for signed in streams:
        stream = signed["stream"]
        binding = {
            "domain": "agentcottage.h1.transport-coverage-signature.v2",
            "role": "transport_observer", "plan_sha256": plan_pin, "roster_sha256": digest(scope_raw),
            "broker_cell_sha256": roster_pin, "item_sha256": digest(canonical(stream)),
        }
        key.verify(bytes.fromhex(signed["signature"]), canonical(binding))
        for entry in stream["entries"]:
            if entry["disposition"]["state"] == "attempted":
                pin = digest(entry["request_json"].encode())
                assert pin not in attempts
                attempts[pin] = entry
    return attempts


def verify_batch_rows(raw_batch, stdout, trust_pin, prior):
    batch, response = json.loads(raw_batch), json.loads(stdout)
    assert batch["schema"] == "agentcottage.h1.coverage-batch.v1"
    assert response["schema"] == "agentcottage.h1.witness-batch-preparation.v1"
    assert (response["batch_sha256"], response["trust_sha256"]) == (digest(raw_batch), trust_pin)
    assert [row["case_id"] for row in response["rows"]] == list(CLOSURE_CASES)
    statements = {}
    for request, returned in zip(batch["rows"], response["rows"], strict=True):
        case_id = returned["case_id"]
        directory = json.loads(request["directory_json"])
        path = f"observations/preparation/{case_id}-acquire"
        for name, file in (("directory_json", "directory.json"), ("capture_json", "readbacks.json")):
            assert request[name].encode() == member(prior, f"{path}/{file}")
        assert (case_id, returned["root"]) == (directory["id"], directory["root"])
        assert returned["directory_sha256"] == digest(request["directory_json"].encode())
        assert returned["prepared"] == load(prior, f"{path}/stdout.json")["prepared"]
        payload = returned["prepared"]["statement"].encode()
        assert digest(payload) == returned["prepared"]["statement_sha256"]
        statements[case_id] = payload
    return statements


def joined_calls(archive, prior, scenario, score, attempts):
    prefix = f"{scenario}/admitted"
    prep = f"{scenario}/observations/preparation"
    trust = member(archive, f"{prep}/trust.json")
    assert digest(trust) == load(archive, f"{prefix}/joint-plan.json")["witness_trust_sha256"]
    cost = load(archive, f"{prefix}/cost.json")
    (cell,) = load(archive, f"{prefix}/runs.json")["cells"]
    allocations = {row["request_id"]: row["beneficiaries"] for row in cell["allocation"]["rows"]}
    launch = {row["id"]: row for row in cost["launches"]}
    meter = {row["event"]["id"]: row for row in cost["meter"]}
    assignments = {row["run"]: row for row in cost["assignments"]}
    reported = {row["id"]: row for row in score["proof"]["metered_preparation_attempts"]}
    calls = load(archive, f"{prep}/observed-calls.json")
    assert list(reported) == [call["id"] for call in calls]
    result = []
    for call in calls:
        ident, kind = call["id"], call["kind"]
        batch_raw = member(archive, f"{prep}/{kind}/batch.json")
        stdout = member(archive, f"{prep}/{kind}/stdout.json")
        assert member(archive, f"{prep}/{kind}/exit.txt") == b"0\n"
        assert member(archive, f"{prep}/{kind}/stderr.log") == b""
        batch_digest = digest(batch_raw)
        assert ident == f"public-coverage-batch-{kind}-{batch_digest}" and batch_digest == call["batch_sha256"]
        statements = verify_batch_rows(batch_raw, stdout, digest(trust), prior)
        assert {root: digest(payload) for root, payload in statements.items()} == call["covered_statements"]
        assert digest(stdout) == call["stdout_sha256"]

        request = member(archive, f"{prep}/{kind}-request.json")
        assert digest(request) == call["request_sha256"]
        boundary = attempts[call["request_sha256"]]
        assert request == launch[ident]["request_json"].encode() == boundary["request_json"].encode()
        run = boundary["run"]
        assert run == launch[ident]["run"] == meter[ident]["run"] == reported[ident]["run"]
        assert assignments[run]["root"] == call["root"] == reported[ident]["root"] == CLOSURE_CASES[0]
        assert allocations[ident] == ["candidate"] and reported[ident]["payer"] == "candidate"
        assert kind == reported[ident]["operation"] and boundary["phase"] == "before_episode"
        assert meter[ident]["units"] == reported[ident]["units"] == 1
        result.append({**call, "run": run, "charge": reported[ident]["units"],
                       "ordinal": boundary["disposition"]["dispatch_ordinal"]})
    return result, trust, statements


def verify_reached(archive, scenario, trust, statements):
    rows = load(archive, f"{scenario}/admitted/source.json")["processes"]
    keys = {r["role"]: Ed25519PublicKey.from_public_bytes(bytes.fromhex(r["public_key_hex"]))
            for r in json.loads(trust)["witnesses"]}
    checked = {}
    candidate = [row for row in rows if ".candidate." in row["run"]]
    assert len(rows) == 48 and len(candidate) == 12
    assert sum(len(row["reads"]) for row in candidate) == 17
    for process in candidate:
        startup = json.loads(process["startup_json"])
        terminal = json.loads(process["terminal_json"])
        root = terminal["case_id"]
        assert startup["trust_json"].encode() == trust
        assert terminal["relied_on_proof"] == (root in statements)
        if root in statements:
            attachments = [json.loads(read["child_input_json"])["response"]["attachments"]
                           for read in process["reads"]]
            ordinal = 2 if root == CLOSURE_CASES[0] else 1
            assert len(attachments) == ordinal and (ordinal == 1 or attachments[0] == [])
            assert [row["witness"] for row in attachments[-1]] == [2, 3]
            for row in attachments[-1]:
                keys[row["witness"]].verify(bytes.fromhex(row["signature_hex"]), statements[root])
            checked[root] = ordinal
    assert set(checked) == set(CLOSURE_CASES)
    return rows, checked


def score_summary(score, calls, name):
    profile, = (row for row in score["report"]["cells"] if row["arms"])
    pairs, = (pair for pair in profile["compared"] if pair["other"] == "schedule_broadcast")
    matches = profile["arms"]["candidate"]
    assert matches["exact"] == 12 and pairs["loss"] == 0
    expected = 18 if name == "one-batch" else 19
    assert matches["charged"] == 17 + sum(call["charge"] for call in calls) == expected
    assert profile["arms"]["schedule_broadcast"]["charged"] == 26
    assert profile["disposition"] == ("passed" if expected == 18 else "failed")
    assert score["report"]["primary_disposition"] == "inconclusive"
    assert score["report"]["primary_inconclusive"] == 98
    assert score["joint"]["assigned"] == 48 and score["joint"]["effect_audit"]["audit_unresolved"] == 0
    return {"inquiry": 17, "candidate": expected, "broadcast": 26, "source_exact": 12, "source_losses": 0,
            "profile_disposition": profile["disposition"], "primary_disposition": "inconclusive",
            "unprovided_primary_profiles": 98, "preparation": expected - 17}


def verify_archive(archive, prior):
    valid_rows = load(prior, "proof-replayed/source.json")["processes"]
    summary = {}
    for scenario in FIXTURES:
        scope = f"{scenario}/admitted"
        score = load(archive, f"{scope}/stdout.json")
        transport = verify_transport(archive, scope)
        assert len(transport) == score["coverage"]["confirmed_attempts"] == (94 if scenario == "one-batch" else 95)
        calls, trust, statements = joined_calls(archive, prior, scenario, score, transport)
        processes, reached = verify_reached(archive, scenario, trust, statements)
        assert processes == valid_rows
        summary[scenario] = {"budget": score_summary(score, calls, scenario), "attempts": calls,
                             "proof_on_reached_ordinals": reached, "confirmed_transport": len(transport)}
    first, second = summary["with-refresh"]["attempts"]
    assert first["request_sha256"] != second["request_sha256"] and first["ordinal"] != second["ordinal"]
    assert first["stdout_sha256"] == second["stdout_sha256"]
    assert first["covered_statements"] == second["covered_statements"]
    omitted_scope = "with-refresh/omitted-refresh"
    omitted = load(archive, f"{omitted_scope}/stdout.json")
    assert member(archive, "with-refresh/admitted/observations.json") == member(archive, f"{omitted_scope}/observations.json")
    issue, = omitted["coverage"]["issues"]
    assert issue["kind"] == "transport_only" and issue["request_sha256"] == second["request_sha256"]
    assert omitted["coverage"]["confirmed_attempts"] == 95 and omitted["report"] is None and omitted["joint"] is None
    return summary


def probe(binary, archive, output):
    base = "one-batch/observations/preparation"
    batch_raw = member(archive, f"{base}/acquire/batch.json")
    base_result = load(archive, f"{base}/acquire/stdout.json")
    trust = member(archive, f"{base}/trust.json")
    trust_path = output / "trust.json"
    trust_path.write_bytes(trust)
    batch = json.loads(batch_raw)
    variants = (
        ("reordered_repin", list(reversed(batch["rows"])), list(reversed(base_result["rows"])), False),
        ("subset_repin", batch["rows"][:-1], base_result["rows"][:-1], False),
        ("reordered_old_pin", list(reversed(batch["rows"])), [], True),
    )
    records = {}
    for name, rows, expected, unchanged_pin in variants:
        data = canonical({**batch, "rows": rows})
        case = output / name
        case.mkdir()
        request = case / "batch.json"
        request.write_bytes(data)
        pin = digest(batch_raw if unchanged_pin else data)
        args = [str(binary), "prepare-h1-coverage-batch", str(request), pin, str(trust_path), digest(trust)]
        result = subprocess.run(args, capture_output=True, check=False, timeout=6)
        (case / "stdout.json").write_bytes(result.stdout)
        (case / "stderr.log").write_bytes(result.stderr)
        if unchanged_pin:
            assert result.returncode == 2 and not result.stdout
            assert b"input for witness batch does not match the pinned SHA-256" in result.stderr
        else:
            assert result.returncode == 0 and not result.stderr
            stdout = json.loads(result.stdout)
            assert stdout == {**base_result, "batch_sha256": pin, "rows": expected}
        records[name] = {"exit": result.returncode, "request_sha256": digest(data), "supplied_pin": pin,
                         "stdout_sha256": digest(result.stdout), "stderr_sha256": digest(result.stderr),
                         "returned_rows": [{"case_id": row["case_id"], "root": row["root"]}
                                           for row in expected]}
    return records


def main():
    batch, previous, binary, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    with open_pinned(batch, BATCH_ARCHIVE_PIN) as archive, open_pinned(previous, PRIOR_ARCHIVE_PIN) as prior:
        summary = verify_archive(archive, prior)
        probes = probe(binary, archive, output)
    result = {"scope": "public_development_fixture", "batch_archive_sha256": BATCH_ARCHIVE_PIN,
              "prior_archive_sha256": PRIOR_ARCHIVE_PIN, "binary_sha256": digest(binary.read_bytes()),
              "profiles": summary, "ordered_batch_probes": probes,
              "refresh_provenance": "distinct requests with identical returned statements and stdout",
              "omitted_refresh": {"confirmed_attempts": 95, "issue": "transport_only", "score": None}}
    (output / "summary.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()

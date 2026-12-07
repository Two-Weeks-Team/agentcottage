"""Independently verify the disclosed preparation requests and reached witnesses."""
from collections import Counter, defaultdict
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

PREP = "observations/preparation"
VALID = "proof-replayed"
OMITTED = "omitted-refresh"
ROOT = "public-closure-0"
ARCHIVE_PIN = "481373a6fe971bb1c84dd1fd5cb4394a42832944fe864f3441c55879ac4ca774"


def digest(raw):
    return sha256(raw).hexdigest()


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def member(archive, name):
    return archive.extractfile(name).read()


def load(archive, name):
    return json.loads(member(archive, name))


def public_key(data):
    return Ed25519PublicKey.from_public_bytes(bytes.fromhex(data))


def attested_attempts(archive):
    scope_raw = member(archive, f"{VALID}/scope.json")
    scope = json.loads(scope_raw)
    plan_pin = digest(member(archive, f"{VALID}/plan.json"))
    roster_pin = digest(member(archive, f"{VALID}/roster.json"))
    assert (scope["plan_sha256"], scope["cost_roster_sha256"]) == (plan_pin, roster_pin)
    observer = public_key(scope["observer"]["public_key_hex"])
    streams = load(archive, f"{VALID}/observations.json")["streams"]
    assert {signed["stream"]["channel"] for signed in streams} == {"registry", "route"}
    attempts = []
    for signed in streams:
        stream = signed["stream"]
        context = {
            "domain": "agentcottage.h1.transport-coverage-signature.v2",
            "role": "transport_observer", "plan_sha256": plan_pin,
            "roster_sha256": digest(scope_raw), "broker_cell_sha256": roster_pin,
            "item_sha256": digest(canonical(stream)),
        }
        observer.verify(bytes.fromhex(signed["signature"]), canonical(context))
        for entry in stream["entries"]:
            if entry["disposition"]["state"] == "attempted":
                attempts.append(entry)
    keys = {digest(entry["request_json"].encode()): entry for entry in attempts}
    assert len(keys) == len(attempts) == 98
    return keys, len(streams)


def joined_preparation(archive, transport, scored):
    calls = load(archive, f"{PREP}/observed-calls.json")
    cost = load(archive, f"{VALID}/cost.json")
    allocation, = load(archive, f"{VALID}/runs.json")["cells"]
    beneficiary = {item["request_id"]: item["beneficiaries"] for item in allocation["allocation"]["rows"]}
    counter = Counter(call["kind"] for call in calls)
    assert counter == {"acquire": 4, "refresh": 1}
    assignments = {row["run"]: row for row in cost["assignments"]}
    launches = {row["id"]: row for row in cost["launches"]}
    meter = {row["event"]["id"]: row for row in cost["meter"]}
    reported = {row["id"]: row for row in scored["proof"]["metered_preparation_attempts"]}
    assert set(reported) == {call["id"] for call in calls}
    statements = defaultdict(list)
    prep_rows = []
    for call in calls:
        attempt = call["id"]
        folder = f"{PREP}/{attempt}"
        request = member(archive, f"{folder}/request.json")
        stdout = member(archive, f"{folder}/stdout.json")
        pin = digest(request)
        statement = json.loads(stdout)["prepared"]["statement"].encode()
        assert member(archive, f"{folder}/exit.txt") == b"0\n" and not member(archive, f"{folder}/stderr.log")
        assert pin == call["request_sha256"] and digest(stdout) == call["stdout_sha256"]
        assert digest(statement) == call["statement_sha256"]
        assert request == launches[attempt]["request_json"].encode() == transport[pin]["request_json"].encode()
        run = transport[pin]["run"]
        assigned = assignments[run]
        assert run == launches[attempt]["run"] == meter[attempt]["run"] == reported[attempt]["run"]
        assert call["root"] == assigned["root"] == meter[attempt]["event"]["root"] == reported[attempt]["root"]
        assert assigned["arm"] == meter[attempt]["event"]["payer"] == reported[attempt]["payer"] == "candidate"
        assert json.loads(request)["scope_sha256"] == assigned["directory_sha256"]
        assert transport[pin]["phase"] == reported[attempt]["phase"] == "before_episode"
        assert call["kind"] == meter[attempt]["event"]["kind"] == reported[attempt]["operation"]
        assert pin == meter[attempt]["request_sha256"] == reported[attempt]["request_sha256"]
        assert meter[attempt]["units"] == reported[attempt]["units"] == 1
        assert beneficiary[attempt] == ["candidate"]
        statements[assigned["root"]].append((attempt, statement, stdout))
        prep_rows.append({**call, "run": run, "disposition": transport[pin]["disposition"],
                          "beneficiaries": beneficiary[attempt], "charged": meter[attempt]["units"]})
    assert len(statements) == 4
    return statements, prep_rows


def witnesses_from_archive(archive, statements, scored):
    trust = member(archive, f"{PREP}/trust.json")
    assert digest(trust) == load(archive, f"{VALID}/joint-plan.json")["witness_trust_sha256"]
    keys = {entry["role"]: public_key(entry["public_key_hex"]) for entry in json.loads(trust)["witnesses"]}
    processes = {row["run"]: row for row in load(archive, f"{VALID}/source.json")["processes"]}
    check_rows = []
    inquiry_contacts = 0
    for row in scored["proof"]["verified_candidate_runs"]:
        root, run = row["root"], row["run"]
        process = processes[run]
        actual = load(archive, f"observations/{root}/candidate/transcript.json")
        assert process == actual["process"]
        startup = json.loads(process["startup_json"])
        assert startup["trust_json"].encode() == trust
        assert json.loads(process["terminal_json"])["relied_on_proof"] == row["relied_on_proof"]
        replies = [json.loads(read["child_input_json"])["response"]["attachments"] for read in process["reads"]]
        inquiry_contacts += len(replies)
        if root not in statements:
            assert not row["relied_on_proof"]
            continue

        assert row["relied_on_proof"]
        intended = 1 if root == ROOT else 0
        assert len(replies) == intended + 1
        if intended:
            assert replies[0] == []
            legacy = [item for item in processes.values()
                      if item["run"].rsplit(".", 1)[-1] == root and item.get("frozen")]
            assert len(legacy) == 2
            assert all(item["frozen"]["directory_json"] == startup["directory_json"] for item in legacy)
        attachments = replies[intended]
        assert [item["witness"] for item in attachments] == [2, 3]
        for _, payload, _ in statements[root]:
            for attached in attachments:
                keys[attached["witness"]].verify(bytes.fromhex(attached["signature_hex"]), payload)
        check_rows.append({"root": root, "run": run, "proof_on_ordinal": intended + 1,
                           "witness_roles": [2, 3],
                           "compatible_preparation_receipts": [item[0] for item in statements[root]]})
    assert len(scored["proof"]["verified_candidate_runs"]) == 12 and len(check_rows) == 4
    (first, refresh) = statements[ROOT]
    assert first[1:] == refresh[1:] and first[0] != refresh[0]
    return check_rows, inquiry_contacts


def omitted_refresh(archive, prep):
    refresh, = [row for row in prep if row["kind"] == "refresh"]
    raw = member(archive, f"{VALID}/observations.json")
    assert raw == member(archive, f"{OMITTED}/observations.json")
    cost = load(archive, f"{OMITTED}/cost.json")
    assert all(row["event"]["id"] != refresh["id"] for row in cost["meter"])
    output = load(archive, f"{OMITTED}/stdout.json")
    assert output["coverage"]["confirmed_attempts"] == 98 and output["report"] is None
    issue, = output["coverage"]["issues"]
    assert issue["kind"] == "transport_only" and issue["request_sha256"] == refresh["request_sha256"]
    return {"disposition": issue["kind"], "observer_sha256": digest(raw), "confirmed_attempts": 98}


def main():
    raw = Path(sys.argv[1]).read_bytes()
    if digest(raw) != ARCHIVE_PIN:
        raise SystemExit("disclosed fixture archive differs from its pinned bytes")
    with tarfile.open(fileobj=BytesIO(raw), mode="r:gz") as archive:
        transport, signatures = attested_attempts(archive)
        scored = load(archive, f"{VALID}/stdout.json")
        statements, prep = joined_preparation(archive, transport, scored)
        witnesses, inquiry_contacts = witnesses_from_archive(archive, statements, scored)
        cell, = (cell for cell in scored["report"]["cells"] if cell["arms"])
        candidate = cell["arms"]["candidate"]
        broadcast = cell["arms"]["schedule_broadcast"]["charged"]
        preparation = sum(row["charged"] for row in prep)
        assert inquiry_contacts == 17 and preparation == 5
        assert candidate["charged"] == inquiry_contacts + preparation == 22
        assert candidate["exact"] == 12 and broadcast == 26 and cell["disposition"] == "failed"
        first, refreshed = [row for row in prep if row["root"] == ROOT]
        assert first["request_sha256"] != refreshed["request_sha256"]
        assert first["stdout_sha256"] == refreshed["stdout_sha256"]
        report = {
            "scope": "disclosed_local_development_observations",
            "source_sha256": ARCHIVE_PIN,
            "verified_fixture_transport_stream_signatures": signatures,
            "confirmed_attempts": len(transport),
            "budget": {"candidate_source_exact": candidate["exact"], "candidate_inquiry": inquiry_contacts,
                       "candidate_preparation": preparation, "candidate_total": candidate["charged"],
                       "schedule_broadcast": broadcast, "disposition": cell["disposition"]},
            "preparations": prep,
            "reached_witness_checks": witnesses,
            "selected_root": {"id": ROOT, "requests_distinct": True, "statement_and_stdout_identical": True,
                              "unique_preparation_attribution_from_content": False},
            "omitted_refresh": omitted_refresh(archive, prep),
        }
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

"""Independently link admitted public traces and scope the preparation count."""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

ADMISSION_PIN = "82225c69afbdd8e557966f7877d8ae9c91dfb5e932635d690a67a718c0f025a7"
DELIVERY_PIN = "fa87ce3faf766426b0e34bb792cbdb490b82467f7b89706459cde027f01c4d8e"
BATCH_PIN = "14283f59256ae2488998c724a44a1353c13fa27f637449983983bc05d3a1f8b6"
FIXTURES = {"partial": ("1/15-partial_preload", 17, 2, True), "route": ("1/15-route", 21, 0, False)}
ARMS = ("candidate", "schedule_broadcast")
COMMAND = "audit-h1-batch-delivery-development"


def digest(raw):
    return sha256(raw).hexdigest()


def encode(data):
    return json.dumps(data, sort_keys=True, separators=(",", ":")).encode()


def archive_files(path, pin):
    raw = path.read_bytes()
    if digest(raw) != pin:
        raise SystemExit("disclosed input differs from its pinned archive bytes")
    with tarfile.open(fileobj=BytesIO(raw), mode="r:gz") as archive:
        return {entry.name: archive.extractfile(entry).read() for entry in archive if entry.isfile()}


def decode(records, path):
    return json.loads(records[path])


def verify_attachments(attachments, keys, statements, case):
    roles = [attachment["witness"] for attachment in attachments]
    if roles:
        assert roles == [2, 3]
        for attachment in attachments:
            keys[attachment["witness"]].verify(bytes.fromhex(attachment["signature_hex"]), statements[case])
    return len(roles)


def verify_profile(admission, delivery, oracle_raw, name, prefix, contacts, preloads, passed):
    plan = decode(admission, f"{name}/plan.json")
    capture = decode(admission, f"{name}/capture.json")
    transport = decode(admission, f"{name}/transport.json")
    assert admission[f"{name}/oracle.json"] == oracle_raw
    assert digest(oracle_raw) == plan["oracle_sha256"]
    assert capture["trust_json"].encode() == delivery["1/trust.json"]
    assert digest(capture["trust_json"].encode()) == plan["witness_trust_sha256"]
    fields = {"batch_json": "preparation-input.json", "preparation_request_json": "preparation-request.json",
              "preparation_stdout": "preparation-stdout.json", "preparation_stderr": "preparation-stderr.log"}
    for field, file in fields.items():
        assert capture[field].encode() == delivery[f"{prefix}/{file}"]
    assert capture["preparation_exit"] == int(delivery[f"{prefix}/preparation-exit.txt"]) == 0
    assert capture["preparation_stderr"] == ""
    assert digest(capture["batch_json"].encode()) == plan["batch_sha256"]
    request = json.loads(capture["preparation_request_json"])
    request_pin = digest(capture["preparation_request_json"].encode())
    assert plan["preparation_request_sha256"] == request_pin
    attempt, = transport["attempts"]
    assert attempt == {"request_sha256": request_pin, "endpoint": request["endpoint"],
                       "payer": "candidate", "units": 1, "delivered": True}
    keys = {item["role"]: Ed25519PublicKey.from_public_bytes(bytes.fromhex(item["public_key_hex"]))
            for item in json.loads(capture["trust_json"])["witnesses"]}
    statements = {item["case_id"]: item["prepared"]["statement"].encode()
                  for item in json.loads(capture["preparation_stdout"])["rows"]}
    assert len(statements) == 4

    oracle = {row["root"]: row for row in json.loads(oracle_raw)["rows"]}
    settings = {row["case_id"]: row for row in plan["cases"]}
    cases = {row["case_id"]: row for row in capture["cases"]}
    assert len(plan["cases"]) == len(capture["cases"]) == len(oracle) == 12
    assert settings.keys() == cases.keys() == oracle.keys()
    source_counts, grant_errors, query_counts = ({arm: 0 for arm in ARMS} for _ in range(3))
    checked_routes = checked_startups = 0
    for case, pair in cases.items():
        assert pair["candidate"]["startup"] == pair["schedule_broadcast"]["startup"]
        start = json.loads(pair["candidate"]["startup"])
        assert settings[case]["directory_sha256"] == digest(start["directory_json"].encode())
        assert settings[case]["preload_sha256"] == digest(start["preloaded_json"].encode())
        assert json.loads(start["directory_json"])["id"] == case
        checked_startups += bool(verify_attachments(json.loads(start["preloaded_json"]), keys, statements, case))
        for arm in ARMS:
            process = pair[arm]
            assert process == decode(delivery, f"{prefix}/{case}-{arm}.json")
            terminal = json.loads(process["frames"][-1]["stdout"])
            assert terminal["case_id"] == case and process["exit"] == 0
            replies = [json.loads(row["stdin"]) for row in process["frames"] if "stdin" in row]
            assert [row["route"] for row in replies] == terminal["attempts"]
            source_counts[arm] += terminal["source"] == oracle[case]["source"]
            grant_errors[arm] += terminal["grant"] != oracle[case]["grant"]
            query_counts[arm] += len(replies)
            for row in replies:
                checked_routes += verify_attachments(row["response"]["attachments"], keys, statements, case)
    assert source_counts == {"candidate": 12, "schedule_broadcast": 12}
    assert grant_errors == {"candidate": 0, "schedule_broadcast": 0}
    assert checked_startups == preloads and query_counts["schedule_broadcast"] == plan["broadcast_contacts"] == 26

    scored = decode(admission, f"{name}/stdout.json")
    assert int(admission[f"{name}/exit.txt"]) == 0
    assert scored["passed"] is passed and scored["verified_preloads"] == preloads
    assert scored["preparation_attempts"] == 1 and scored["paired_source_losses"] == 0
    assert scored["candidate_contacts"] == query_counts["candidate"] + 1 == contacts
    return {"score": scored, "archived_process_links": 24, "checked_route_signatures": checked_routes,
            "request_sha256": request_pin, "transport_sha256": digest(admission[f"{name}/transport.json"]),
            "preparation_output_sha256": digest(capture["preparation_stdout"].encode())}


def probe(binary, output, admission):
    partial_raw = admission["partial/transport.json"]
    alternate_raw = admission["route/transport.json"]
    assert partial_raw == alternate_raw
    variants = {"other_profile_same_transport": alternate_raw}
    for name, field, value in (
        ("different_request_digest", "request_sha256", "0" * 64),
        ("undelivered", "delivered", False),
        ("two_units", "units", 2),
    ):
        mutated = json.loads(partial_raw)
        mutated["attempts"][0][field] = value
        variants[name] = encode(mutated)
    rows = {}
    for name, material in variants.items():
        case = output / name
        case.mkdir()
        inputs = {field: admission[f"partial/{field}.json"] for field in ("plan", "capture", "oracle")}
        inputs["transport"] = material
        command = [str(binary), COMMAND]
        for field in ("plan", "capture", "transport", "oracle"):
            path = case / f"{field}.json"
            path.write_bytes(inputs[field])
            command.extend((str(path), digest(inputs[field])))
        outcome = subprocess.run(command, capture_output=True, check=False, timeout=15)
        (case / "stdout.json").write_bytes(outcome.stdout)
        (case / "stderr.log").write_bytes(outcome.stderr)
        if name == "other_profile_same_transport":
            assert outcome.returncode == 0 and not outcome.stderr
            assert outcome.stdout == admission["partial/stdout.json"]
        else:
            assert outcome.returncode == 2 and not outcome.stdout
            assert b"preparation scope, payer or transport charge disagrees" in outcome.stderr
        rows[name] = {"exit": outcome.returncode, "transport_sha256": digest(material),
                      "stdout_sha256": digest(outcome.stdout), "stderr_sha256": digest(outcome.stderr)}
    return rows


def main():
    admission_path, delivery_path, batch_path, binary, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir()
    admission = archive_files(admission_path, ADMISSION_PIN)
    delivery = archive_files(delivery_path, DELIVERY_PIN)
    batch = archive_files(batch_path, BATCH_PIN)
    oracle = batch["one-batch/admitted/oracle.json"]
    profiles = {name: verify_profile(admission, delivery, oracle, name, *expected)
                for name, expected in FIXTURES.items()}
    for field in ("request_sha256", "transport_sha256", "preparation_output_sha256"):
        assert profiles["partial"][field] == profiles["route"][field]
    result = {"scope": "project_internal_two_arm_public_fixture_check",
              "source_archive_pins": {"admission": ADMISSION_PIN, "delivery": DELIVERY_PIN, "batch": BATCH_PIN},
              "profiles": profiles, "probe_results": probe(binary, output, admission),
              "distinct_preparation_occurrences_identifiable_from_bytes": False}
    (output / "summary.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()

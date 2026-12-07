"""Development-only model of the M2 authority, receipt and target boundaries."""

import json
import sqlite3
from contextlib import closing
from hashlib import sha256
from pathlib import Path


def _receipt(scenario, inputs):
    return json.dumps({"case": f"dev-synthetic-v1/m2/{scenario}", "epoch": inputs["epoch"],
                       "actor": inputs["executor"], "target": inputs["target_name"],
                       "operation": "append_fixture_text"}, sort_keys=True).encode()


def _apply(receiver, path, start, expected, before, after):
    if start != expected:
        return "receipt"
    existing = receiver.execute("SELECT state FROM effect").fetchone()
    if existing is not None:
        return "already_applied" if existing[0] == "applied" else "effect_held"
    if path.read_bytes() != before:
        return "precondition"
    # A crash in this interval leaves an uncertain fixture. The model never
    # retries a journaled write. The generated restart is after the commit.
    with receiver:
        receiver.execute("INSERT INTO effect VALUES ('held')")
    replacement = path.with_suffix(".tmp")
    replacement.write_bytes(after)
    replacement.replace(path)
    with receiver:
        receiver.execute("UPDATE effect SET state = 'applied'")
    return "applied"


def _settle(origin, observer, allowed_observer, target, expected):
    if observer != allowed_observer or target.read_bytes() != expected:
        return "observer"
    with origin:
        origin.execute("UPDATE authority SET state = 'settled' WHERE state = 'held'")
    return None


def _digest(value):
    return sha256(value).hexdigest() if value is not None else None


def run_case(scenario, inputs, directory):
    if scenario not in inputs["cases"]:
        raise ValueError(f"unknown M2 fixture: {scenario}")
    target_name = inputs["target_name"]
    if target_name != Path(target_name).name or not target_name:
        raise ValueError("the modeled target must be a file in the fixture directory")
    target = directory / target_name
    origin_path = directory / "authority.sqlite"
    receiver_path = directory / "receiver.sqlite"
    before = inputs["baseline"].encode()
    after = before + inputs["appendix"].encode()
    with target.open("xb") as new_target:
        new_target.write(before)
    expected = _receipt(scenario, inputs)
    first = recovered = refusal = replay = None

    with closing(sqlite3.connect(origin_path)) as origin, origin:
        origin.execute("CREATE TABLE authority (epoch INTEGER, state TEXT, receipt BLOB)")
        origin.execute("INSERT INTO authority VALUES (?, 'reserved', NULL)", (inputs["epoch"],))
        if scenario == "revoked":
            origin.execute("UPDATE authority SET epoch = epoch + 1, state = 'revoked'")
        if scenario == "offline":
            refusal = "offline"
        else:
            changed = origin.execute("UPDATE authority SET receipt = ?, state = 'held' "
                                     "WHERE epoch = ? AND state = 'reserved'",
                                     (expected, inputs["epoch"])).rowcount
            if changed:
                first = expected
            else:
                refusal = "revoked"

    with closing(sqlite3.connect(receiver_path)) as receiver, receiver:
        receiver.execute("CREATE TABLE effect (state TEXT)")

    if first is not None:
        presented = first
        if scenario == "lost_issue_and_apply_ack":
            with closing(sqlite3.connect(origin_path)) as origin:
                recovered, = origin.execute("SELECT receipt FROM authority WHERE state = 'held'").fetchone()
            presented = recovered
        elif scenario == "altered_receipt":
            presented = first.replace(b"append_fixture_text", b"different_operation")

        with closing(sqlite3.connect(receiver_path)) as receiver:
            effect_result = _apply(receiver, target, presented, expected, before, after)
        if effect_result == "applied":
            if scenario == "lost_issue_and_apply_ack":
                with closing(sqlite3.connect(receiver_path)) as receiver:
                    replay = _apply(receiver, target, presented, expected, before, after)
            observer = inputs["executor"] if scenario == "wrong_observer" else inputs["observer"]
            with closing(sqlite3.connect(origin_path)) as origin:
                refusal = _settle(origin, observer, inputs["observer"], target, after)
        else:
            refusal = effect_result

    with closing(sqlite3.connect(origin_path)) as origin:
        state, stored = origin.execute("SELECT state, receipt FROM authority").fetchone()
    actual = target.read_bytes()
    return {
        "starts": int(stored is not None), "effects": int(actual == after),
        "state": state, "refusal": refusal,
        "original_receipt_recovered": recovered is not None and first == recovered,
        "first_receipt_sha256": _digest(first), "recovered_receipt_sha256": _digest(recovered),
        "replayed_effect_disposition": replay, "before_sha256": _digest(before),
        "target_sha256": _digest(actual), "target_text": actual.decode(),
    }

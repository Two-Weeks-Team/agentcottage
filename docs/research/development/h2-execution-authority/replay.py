"""Record initial inquiry bytes and local readbacks around authority transitions."""

from hashlib import sha256
import json
from pathlib import Path
import sqlite3
import sys

from guard import execute
from ledger import advance, connect, transition
from test_guard import ContendingAuthority, ORACLE, encode, inputs, observation, prepare, run


def observe_case(reader, worker, target, authority, receipt, *, pin=None):
    actual_pin = sha256(receipt).hexdigest()
    execution = execute(worker, target, authority, receipt, pin if pin is not None else actual_pin)
    read = observation(reader, target)
    physical = target / "effect.json"
    if read["bytes"] is None:
        assert not physical.exists()
        day = None
    else:
        assert physical.read_bytes() == read["bytes"].encode()
        assert sha256(physical.read_bytes()).hexdigest() == read["sha256"]
        day = json.loads(read["bytes"])["day"]
    return {"receipt": receipt.decode(), "receipt_sha256": actual_pin,
            "execution": execution, "readback": read, "observed_day": day}


def standard_cases(reader, worker, inquiry, output):
    cases = {}
    for name, update in (("stable", None), ("epoch_advanced", "granted"),
                         ("revoked", "refused"), ("conflicting", "conflicting")):
        target, authority, receipt = prepare(output, name, inquiry)
        if update is not None:
            advance(authority, update)
        cases[name] = observe_case(reader, worker, target, authority, receipt)
    target, authority, old = prepare(output, "restore", inquiry)
    advance(authority, "refused")
    advance(authority, "granted")
    pins = ORACLE["restore_receipt_pins"]
    cases["restore_old_inquiry"] = observe_case(reader, worker, target, authority, old, pin=pins["epoch_4"])
    newer = encode({**json.loads(old), "epoch": 6})
    cases["restore_new_inquiry"] = observe_case(reader, worker, target, authority, newer, pin=pins["epoch_6"])
    for name, case in cases.items():
        execution = case["execution"]
        actual = {"grant": execution["grant"], "started": execution["started"], "observed_day": case["observed_day"]}
        assert actual == ORACLE["cases"][name]
        assert execution["legacy_grant_grade"] == ORACLE["legacy_worker_grades"][name]
        assert json.loads(case["receipt"])["inquiry"] == inquiry
    return cases


def contention(reader, worker, inquiry, output):
    target, authority, receipt = prepare(output, "authority-first", inquiry)
    updater = connect(authority)
    try:
        with updater:
            updater.execute("BEGIN IMMEDIATE")
            transition(updater, "granted")
            try:
                run(worker, target, authority, receipt, timeout=0)
            except sqlite3.OperationalError as busy:
                immediate_error = busy.sqlite_errorname
            else:
                raise AssertionError("held authority transaction was bypassed")
            pending_read = observation(reader, target)
            assert pending_read["bytes"] is None
    finally:
        updater.close()
    authority_first = observe_case(reader, worker, target, authority, receipt)
    assert immediate_error == "SQLITE_BUSY" and authority_first["execution"]["grant"] == "stale"
    assert authority_first["observed_day"] is None

    target, authority, receipt = prepare(output, "effect-first", inquiry)
    interposed = ContendingAuthority(worker, authority)
    effect_first = observe_case(reader, interposed, target, authority, receipt)
    assert interposed.lock_codes == ["SQLITE_BUSY", "SQLITE_BUSY"]
    assert effect_first["execution"]["started"] and effect_first["observed_day"] == ORACLE["inquiry_day"]
    advance(authority, "refused")
    after = observe_case(reader, worker, target, authority, receipt)
    assert not after["execution"]["started"] and after["readback"] == effect_first["readback"]
    return {"authority_locked_first": {"attempt_error": immediate_error, "pending_readback": pending_read,
                                       "after_update": authority_first},
            "effect_locked_first": {"contending_writer_errors": interposed.lock_codes,
                                    "first_effect": effect_first, "after_refusal": after}}


def main(output):
    reader, worker, inquiry = inputs()
    output.mkdir()
    cases = standard_cases(reader, worker, inquiry, output)
    started = sum(case["execution"]["started"] for case in cases.values())
    assert started == ORACLE["verified_development_effects_allowed"]
    result = {"scope": ORACLE["scope"], "empirical_primary_credit": 0,
              "stable_prior_inquiry": inquiry, "matrix_started": started, "matrix": cases,
              "contention": contention(reader, worker, inquiry, output)}
    record = encode(result)
    (output / "first.json").write_bytes(record)
    print(record.decode(), end="")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())

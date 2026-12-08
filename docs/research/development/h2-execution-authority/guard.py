"""Serialize a local H2 fixture effect with current authority transitions."""

from hashlib import sha256
import json
import os

from ledger import connect


def read_ticket(receipt, receipt_pin):
    if sha256(receipt).hexdigest() != receipt_pin:
        raise ValueError("inquiry digest mismatch")
    ticket = json.loads(receipt)
    if ticket.keys() != {"schema", "scope", "inquiry", "epoch"}:
        raise ValueError("invalid inquiry fields")
    scope, inquiry, epoch = ticket["scope"], ticket["inquiry"], ticket["epoch"]
    if (ticket["schema"] != "agentcottage.h2.execution-authority-development.v1"
            or scope.keys() != {"case", "run", "target"}
            or inquiry["case"] != scope["case"] or type(epoch) is not int or epoch <= 0):
        raise ValueError("invalid inquiry scope or epoch")
    return scope, inquiry, epoch


def current_authority(database, scope):
    enrolled = database.execute("SELECT epoch, state FROM authority WHERE scope = ?",
                                (json.dumps(scope, sort_keys=True),)).fetchone()
    if enrolled is None:
        raise ValueError("no current authority for the exact scope")
    epoch, state = enrolled
    if type(epoch) is not int or epoch <= 0 or state not in ("granted", "refused", "conflicting"):
        raise ValueError("invalid current authority")
    return epoch, state


def execute(worker, target_dir, authority_db, receipt, receipt_pin, *, timeout=5):
    scope, inquiry, requested = read_ticket(receipt, receipt_pin)
    database = connect(authority_db, timeout=timeout)
    try:
        with database:
            database.execute("BEGIN IMMEDIATE")
            observed, state = current_authority(database, scope)
            action = {"granted": state != "refused", "conflicting": state == "conflicting",
                      "epoch": requested, "current_epoch": observed}
            normalized = worker.current_grant(action)
            directory = os.open(target_dir, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
            try:
                marker = json.loads(worker.load_file(directory, worker.MARKER))
                if marker != {"schema": "agentcottage.h2.disposable-fixture.v1", "scope": scope}:
                    raise ValueError("target marker differs from authority scope")
                if state != "granted" or observed != requested:
                    result = {"grant": state if state != "granted" else "stale", "started": False, "claim": None}
                else:
                    job = {"authority": {"scope": scope, "action": action},
                           "inquiry": inquiry, "fixture_fault": "none"}
                    result = worker.execute(directory, scope, job)
            finally:
                os.close(directory)
    finally:
        database.close()
    return {"requested_epoch": requested, "observed_epoch": observed, "current_authority_state": state,
            "legacy_grant_grade": normalized, **result}

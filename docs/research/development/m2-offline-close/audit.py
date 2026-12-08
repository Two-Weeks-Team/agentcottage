"""Check disclosed M2 offline-probe evidence without performing an operation."""

import re


TERMINAL_KEYS = ("request_sha256", "attempt", "route", "preparation")
JOURNAL_KEYS = ("preparation", "nonce", "epoch", "journal_generation")
TERMINAL_KINDS = ("definitive_non_delivery", "durable_cancel", "durable_transport_expiry")


def valid_bounds(bounds):
    return (isinstance(bounds, list) and len(bounds) == 2
            and all(type(point) is int for point in bounds) and 0 <= bounds[0] <= bounds[1])


def before(first, second):
    return valid_bounds(first) and valid_bounds(second) and first[1] < second[0]


def same_scope(record, scope, fields):
    return isinstance(record, dict) and all(
        type(record.get(key)) is type(scope[key]) and record[key] == scope[key] for key in fields
    )


def terminal_proven(scope, record):
    terminal = record.get("terminal")
    return (
        record.get("failure") == "offline_transport_failure"
        and same_scope(terminal, scope, TERMINAL_KEYS)
        and terminal.get("recorder") == "fixture-independent-transport"
        and terminal.get("kind") in TERMINAL_KINDS
        and terminal.get("durable_no_later_delivery") is True
        and before(record.get("isolated"), record.get("submitted"))
        and before(record.get("submitted"), terminal.get("recorded"))
        and before(terminal.get("recorded"), record.get("restored"))
    )


def journal_disposition(scope, record):
    observed = record.get("observation")
    if not (same_scope(observed, scope, JOURNAL_KEYS)
            and observed.get("recorder") == "fixture-independent-journal" and valid_bounds(observed.get("recorded"))):
        return "unresolved", None
    start = observed.get("start_sha256")
    if observed.get("state") == "held" and isinstance(start, str) and re.fullmatch(r"[0-9a-f]{64}", start):
        return "committed", start
    unused = (observed.get("state") == "reserved_unused" and "start_sha256" in observed and start is None
              and observed.get("baseline_sha256") == scope["baseline_sha256"]
              and before(record.get("restored"), observed.get("recorded")))
    return ("unused" if unused else "unresolved"), None


def assess(scope, record):
    terminal = "closed" if terminal_proven(scope, record) else "unresolved"
    journal, start = journal_disposition(scope, record)
    disposition = "await_reconciliation"
    if journal == "committed":
        disposition = "halt_committed_start"
    elif terminal == "closed" and journal == "unused":
        disposition = "qualified_fixture"
    return {"disposition": disposition, "terminal": terminal, "journal": journal,
            "retained_committed_start_sha256": start}

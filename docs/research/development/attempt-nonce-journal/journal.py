"""Reserve request nonces in a disposable development journal."""

import argparse
from contextlib import closing
import hashlib
import json
from pathlib import Path
import re
import sqlite3
import sys


def digest(data):
    return hashlib.sha256(data).hexdigest()


def valid_ref(value):
    return isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9._-]+", value) is not None


def unique_keys(pairs):
    document = {}
    for key, value in pairs:
        if key in document:
            raise ValueError("duplicate JSON field in reservation")
        document[key] = value
    return document


def load_batch(path, batch_pin):
    raw = path.read_bytes()
    if digest(raw) != batch_pin:
        raise ValueError("reservation batch pin mismatch")
    batch = json.loads(raw, object_pairs_hook=unique_keys)
    if batch["schema"] != "agentcottage.attempt-nonce-development.v1":
        raise ValueError("unexpected reservation batch schema")
    if not valid_ref(batch["journal_id"]) or not valid_ref(batch["cohort"]):
        raise ValueError("invalid journal or cohort identity")
    if not isinstance(batch["rows"], list) or not batch["rows"]:
        raise ValueError("reservation batch requires attempts")

    attempts = []
    for row in batch["rows"]:
        if not valid_ref(row["attempt_id"]):
            raise ValueError("invalid attempt identity")
        request_raw = row["request_json"].encode()
        request_pin = digest(request_raw)
        if row["request_sha256"] != request_pin:
            raise ValueError("reservation request pin mismatch")
        request = json.loads(request_raw, object_pairs_hook=unique_keys)
        nonce = request["nonce"]
        if request["schema"] != "agentcottage.broker-request-development.v1" or (
            not isinstance(nonce, str) or re.fullmatch(r"[0-9a-f]{64}", nonce) is None
        ):
            raise ValueError("invalid broker request schema or nonce")
        attempts.append({"attempt_id": row["attempt_id"], "request_sha256": request_pin, "nonce": nonce})
    return batch["journal_id"], batch["cohort"], attempts


def connect(path, mode):
    try:
        return sqlite3.connect(path.resolve().as_uri() + f"?mode={mode}", timeout=3, isolation_level=None)
    except sqlite3.OperationalError as error:
        raise ValueError("journal unavailable") from error


def initialize(path, journal):
    if not valid_ref(journal):
        raise ValueError("invalid journal identity")
    with path.open("xb"):
        pass
    with closing(connect(path, "rw")) as db:
        db.execute("BEGIN IMMEDIATE")
        with db:
            db.execute("CREATE TABLE identity (journal TEXT PRIMARY KEY)")
            db.execute("INSERT INTO identity VALUES (?)", (journal,))
            db.execute("CREATE TABLE receipts (batch_sha256 TEXT PRIMARY KEY, json TEXT NOT NULL)")
            db.execute(
                "CREATE TABLE reservations ("
                "nonce TEXT PRIMARY KEY, request_sha256 TEXT NOT NULL UNIQUE, "
                "cohort TEXT NOT NULL, attempt_id TEXT NOT NULL, UNIQUE (cohort, attempt_id))"
            )


def require_identity(db, journal):
    if db.execute("SELECT journal FROM identity").fetchall() != [(journal,)]:
        raise ValueError("reservation batch names a different journal")


def reserve(db, batch_pin, journal, cohort, attempts):
    receipt = json.dumps({
        "scope": "synthetic pre-dispatch reservation",
        "batch_sha256": batch_pin,
        "journal_id": journal,
        "cohort": cohort,
        "attempts": attempts,
    }, indent=2, sort_keys=True)
    db.execute("BEGIN IMMEDIATE")
    try:
        with db:
            require_identity(db, journal)
            db.executemany(
                "INSERT INTO reservations VALUES (?, ?, ?, ?)",
                [(row["nonce"], row["request_sha256"], cohort, row["attempt_id"]) for row in attempts],
            )
            db.execute("INSERT INTO receipts VALUES (?, ?)", (batch_pin, receipt))
    except sqlite3.IntegrityError as error:
        raise ValueError("request nonce, digest or attempt already reserved") from error
    return receipt


def audit(db, batch_pin, journal):
    require_identity(db, journal)
    row = db.execute("SELECT json FROM receipts WHERE batch_sha256 = ?", (batch_pin,)).fetchone()
    if row is None:
        raise ValueError("no committed receipt for that batch")
    return row[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    init = commands.add_parser("init")
    init.add_argument("database", type=Path)
    init.add_argument("journal_id")
    for name in ("reserve", "audit"):
        command = commands.add_parser(name)
        command.add_argument("database", type=Path)
        command.add_argument("batch", type=Path)
        command.add_argument("batch_sha256")
    args = parser.parse_args()

    try:
        if args.command == "init":
            initialize(args.database, args.journal_id)
            return 0
        batch_pin = args.batch_sha256
        journal, cohort, attempts = load_batch(args.batch, batch_pin)
        mode = "rw" if args.command == "reserve" else "ro"
        with closing(connect(args.database, mode)) as db:
            receipt = (reserve(db, batch_pin, journal, cohort, attempts) if args.command == "reserve"
                       else audit(db, batch_pin, journal))
    except (OSError, ValueError, KeyError, AttributeError, TypeError, sqlite3.Error) as error:
        print(f"nonce journal refused: {error}", file=sys.stderr)
        return 2
    print(receipt)
    return 0


if __name__ == "__main__":
    sys.exit(main())

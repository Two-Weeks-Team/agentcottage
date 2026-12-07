"""Read a disposable nonce journal and check its independently pinned prior state."""

import argparse
from contextlib import closing
import hashlib
import json
from pathlib import Path
import sqlite3
import sys


SCHEMA = "agentcottage.attempt-nonce-checkpoint-development.v1"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encoded(document):
    return (json.dumps(document, indent=2, sort_keys=True) + "\n").encode()


def observe(path):
    database = path.resolve().as_uri() + "?mode=ro"
    with closing(sqlite3.connect(database, uri=True, timeout=3)) as db:
        db.execute("BEGIN")
        with db:
            (identity,), = db.execute("SELECT journal FROM identity").fetchall()
            reservations = {
                nonce: {"request_sha256": request, "cohort": cohort, "attempt_id": attempt}
                for nonce, request, cohort, attempt in db.execute(
                    "SELECT nonce, request_sha256, cohort, attempt_id FROM reservations"
                )
            }
            receipts = {
                batch: digest((text + "\n").encode())
                for batch, text in db.execute("SELECT batch_sha256, json FROM receipts")
            }
    return {"schema": SCHEMA, "journal_id": identity, "reservations": reservations, "receipts": receipts}


def load_checkpoint(path, pin):
    raw = path.read_bytes()
    if digest(raw) != pin:
        raise ValueError("checkpoint digest mismatch")
    checkpoint = json.loads(raw)
    if checkpoint["schema"] != SCHEMA or not all(
        isinstance(checkpoint[field], dict) for field in ("receipts", "reservations")
    ):
        raise ValueError("invalid checkpoint structure")
    return checkpoint


def verify(checkpoint, observed, pin):
    if checkpoint["journal_id"] != observed["journal_id"]:
        raise ValueError("checkpoint belongs to a different journal")
    for name, singular in (("reservations", "reservation"), ("receipts", "receipt")):
        for identity, expected in checkpoint[name].items():
            if identity not in observed[name]:
                raise ValueError(f"witnessed {singular} missing")
            if observed[name][identity] != expected:
                raise ValueError(f"witnessed {singular} changed")
    return {
        "scope": "disposable local checkpoint comparison",
        "journal_id": observed["journal_id"],
        "witnessed_checkpoint_sha256": pin,
        "observed_checkpoint_sha256": digest(encoded(observed)),
        "witnessed_reservations": len(checkpoint["reservations"]),
        "witnessed_receipts": len(checkpoint["receipts"]),
        "current_reservations": len(observed["reservations"]),
        "current_receipts": len(observed["receipts"]),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    capture = commands.add_parser("capture")
    capture.add_argument("database", type=Path)
    comparison = commands.add_parser("verify")
    comparison.add_argument("database", type=Path)
    comparison.add_argument("checkpoint", type=Path)
    comparison.add_argument("checkpoint_sha256")
    args = parser.parse_args()
    try:
        if args.command == "capture":
            report = observe(args.database)
        else:
            pin = args.checkpoint_sha256
            checkpoint = load_checkpoint(args.checkpoint, pin)
            report = verify(checkpoint, observe(args.database), pin)
    except (OSError, KeyError, ValueError, TypeError, sqlite3.Error) as error:
        print(f"checkpoint refused: {error}", file=sys.stderr)
        return 2
    sys.stdout.buffer.write(encoded(report))
    return 0


if __name__ == "__main__":
    sys.exit(main())

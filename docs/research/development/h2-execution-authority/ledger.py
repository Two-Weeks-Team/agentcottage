"""A coordinator-owned authority fixture for the disposable H2 replay."""

import json
from pathlib import Path
import sqlite3


def connect(path, *, timeout=5):
    return sqlite3.connect(Path(path).resolve().as_uri() + "?mode=rw", uri=True, timeout=timeout)


def enroll(path, scope, epoch):
    if path.exists():
        raise ValueError("the fixture authority is already enrolled")
    database = sqlite3.connect(path)
    try:
        with database:
            database.execute("CREATE TABLE authority (scope TEXT PRIMARY KEY, epoch INTEGER NOT NULL, state TEXT NOT NULL)")
            database.execute("INSERT INTO authority VALUES (?, ?, ?)", (json.dumps(scope, sort_keys=True), epoch, "granted"))
    finally:
        database.close()


def transition(database, state):
    if state not in ("granted", "refused", "conflicting"):
        raise ValueError("unknown fixture state")
    cursor = database.execute("UPDATE authority SET epoch = epoch + 1, state = ?", (state,))
    if cursor.rowcount != 1:
        raise ValueError("expected exactly one enrolled authority")


def advance(path, state):
    database = connect(path)
    try:
        with database:
            database.execute("BEGIN IMMEDIATE")
            transition(database, state)
    finally:
        database.close()

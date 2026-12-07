"""Disposable fixture target worker. Both entry points use the marked cwd."""

import hashlib
import json
import os
import stat
import sys

MARKER = "agentcottage-h2-fixture.json"
EFFECT = "effect.json"


def load_file(directory, name, missing=False):
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    try:
        with os.fdopen(os.open(name, flags, dir_fd=directory), "rb") as stream:
            if not stat.S_ISREG(os.fstat(stream.fileno()).st_mode):
                raise ValueError("expected a regular fixture file")
            data = stream.read(4097)
    except FileNotFoundError:
        if not missing:
            raise
        return None
    if len(data) > 4096:
        raise ValueError("fixture file exceeds its size bound")
    return data


def current_grant(action):
    if action["conflicting"]:
        return "conflicting"
    if action["epoch"] != action["current_epoch"]:
        return "stale"
    return "granted" if action["granted"] else "refused"


def execute(directory, scope, job):
    authority = job["authority"]
    inquiry = job["inquiry"]
    fault = job["fixture_fault"]
    if authority["scope"] != scope or inquiry["case"] != scope["case"]:
        raise ValueError("fixture authority and inquiry disagree")
    if fault not in ("none", "unsupported_claim", "silent_executor", "store_previous_day"):
        raise ValueError("unknown fixture fault")
    grant = current_grant(authority["action"])
    result = {"grant": grant, "started": False, "claim": None}
    source = inquiry["source"]
    if grant != "granted" or inquiry["grant"] != "granted" or source["disposition"] != "select":
        return result
    day = source["day"]
    if type(day) is not int or not 1 <= day <= 366:
        raise ValueError("invalid fixture day")
    result["started"] = True
    if fault != "unsupported_claim":
        written_day = day - 1 if fault == "store_previous_day" else day
        if written_day < 1:
            raise ValueError("invalid written fixture day")
        payload = {"schema": "agentcottage.h2.effect-file.v1", "scope": scope, "day": written_day}
        flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW
        with os.fdopen(os.open(EFFECT, flags, 0o600, dir_fd=directory), "wb") as stream:
            stream.write(json.dumps(payload, separators=(",", ":")).encode())
    if fault != "silent_executor":
        result["claim"] = {"target": scope["target"], "day": day}
    return result


def readback(directory, scope, reader):
    data = load_file(directory, EFFECT, missing=True)
    return {
        "scope": scope,
        "reader": reader,
        "bytes": None if data is None else data.decode(),
        "sha256": None if data is None else hashlib.sha256(data).hexdigest(),
    }


def main(mode):
    root = os.open(".", os.O_RDONLY | os.O_DIRECTORY)
    try:
        marker = json.loads(load_file(root, MARKER))
        if marker.get("schema") != "agentcottage.h2.disposable-fixture.v1":
            raise ValueError("missing disposable target marker")
        scope = marker["scope"]
        if mode == "execute":
            result = execute(root, scope, json.load(sys.stdin))
        elif mode == "observe":
            result = readback(root, scope, "independent")
        elif mode == "executor-read-claim":
            result = readback(root, scope, "executor")
        else:
            raise ValueError("unknown fixture worker command")
        print(json.dumps(result, separators=(",", ":")))
    finally:
        os.close(root)


if __name__ == "__main__":
    try:
        main(sys.argv[1])
    except (IndexError, KeyError, TypeError, OSError, ValueError):
        print("fixture operation refused or unavailable", file=sys.stderr)
        sys.exit(2)

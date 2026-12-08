"""Write or read the disposable effect file in a separate fixture process."""

from hashlib import sha256
import json
from pathlib import Path
import sys


def payload(day):
    return f"day={day}\n".encode("ascii")


def main(verb, target, *argument):
    file = Path(target) / "effect.txt"
    if verb == "write":
        raw = payload(int(argument[0]))
        file.write_bytes(raw)
    elif verb == "read":
        raw = file.read_bytes()
    else:
        raise ValueError("unexpected action")
    day = int(raw.removeprefix(b"day=").rstrip(b"\n"))
    if raw != payload(day):
        raise ValueError("unexpected fixture bytes")
    print(json.dumps({"day": day, "sha256": sha256(raw).hexdigest(), "literal": raw.decode("ascii")}))


if __name__ == "__main__":
    main(*sys.argv[1:])

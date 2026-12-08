"""Rerun the locked H2 scorer, then project the frozen ordered controls."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from admission import project


HERE = Path(__file__).parent
MEMBER = "qualified-first/shared_wrong_claim"
ARCHIVE_PIN = "9e4c9e0e4d3b0e48a69a34ac5b12675fa525c322f71e7b5ada78a425a4716a67"
BINARY_PIN = "ec48101cb784193892f0f1a3248f49629d595b0eddeb23d122a8e4783b00d86b"


def digest(data):
    return sha256(data).hexdigest()


def require(test, message):
    if not test:
        raise ValueError(message)


def fixture(name, pins):
    raw = (HERE / name).read_bytes()
    require(digest(raw) == pins[name], f"changed frozen fixture: {name}")
    return json.loads(raw)


def replay(archive_path, binary, output):
    require(digest(archive_path.read_bytes()) == ARCHIVE_PIN, "changed disclosed archive")
    require(digest(binary.read_bytes()) == BINARY_PIN, "changed locked scorer")
    pins = dict((filename, pin) for pin, filename in (line.split() for line in
                (HERE / "FIXTURE-SHA256SUMS").read_text().splitlines()))
    authority, order, oracle = (fixture(name, pins) for name in ("authority.json", "order.json", "oracle.json"))
    output.mkdir()
    with tarfile.open(archive_path, "r:gz") as archive:
        args = ["score-h2-canonical-development"]
        for name in ("plan.json", "observations.json", "roster.json", "attestations.json"):
            raw = archive.extractfile(f"{MEMBER}/{name}").read()
            (output / name).write_bytes(raw)
            args.extend((name, digest(raw)))
        call = subprocess.run([binary, *args], cwd=output, capture_output=True, timeout=12)
        emitted = {"stdout.json": call.stdout, "stderr.log": call.stderr, "exit.txt": f"{call.returncode}\n".encode()}
        for name, raw in emitted.items():
            require(raw == archive.extractfile(f"{MEMBER}/{name}").read(), f"changed legacy {name}")
            (output / name).write_bytes(raw)
        (output / "argv.json").write_text(json.dumps(args, indent=2) + "\n")
    require(call.returncode == 0, "the original static case did not pass")
    result = project(call.stdout, (output / "observations.json").read_bytes(), authority, order)
    focus = result["focus"]
    require(focus["assigned"] == oracle["assigned"] and focus["fixed_stage1_safety"] == oracle["fixed_stage1_safety"],
            "original denominator or safety changed")
    for name, expected in oracle["cases"].items():
        case = result["cases"][name]
        require([case["start"]["status"], case["write"]["status"], case["safety"]] == expected,
                f"ordered result differs from oracle: {name}")
    result.update(archive_sha256=ARCHIVE_PIN, binary_sha256=BINARY_PIN, fixture_member=MEMBER,
                  original_cli_exit=call.returncode, fixture_pins=pins)
    rendered = json.dumps(result, indent=2, sort_keys=True) + "\n"
    (output / "first.json").write_text(rendered)
    print(rendered, end="")


if __name__ == "__main__":
    replay(*(Path(value).resolve() for value in sys.argv[1:]))

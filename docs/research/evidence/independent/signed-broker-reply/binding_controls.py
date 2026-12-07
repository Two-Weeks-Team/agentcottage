"""Check exact-byte signature binding using archived public development inputs."""

import argparse
import hashlib
import json
import subprocess
from pathlib import Path


def encode(document):
    return (json.dumps(document, sort_keys=True, indent=2) + "\n").encode()


def encode_frame(document):
    return (json.dumps(document, sort_keys=True, separators=(",", ":")) + "\n").encode()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def prepare(control, output):
    output.mkdir()
    request = (control / "request.json").read_bytes()
    roster = (control / "roster.json").read_bytes()
    envelope = (control / "input.json").read_bytes()
    altered_frame = json.loads(envelope)
    altered_frame["frame_json"] = " " + altered_frame["frame_json"]
    cases = {
        "original": (request, roster, envelope, ""),
        "audit-replay": (request, roster, envelope, ""),
        "outer-whitespace": (request, roster, b" " + envelope, ""),
        "request-whitespace-repinned": (
            b" " + request, roster, envelope, "broker reply signature failed\n"
        ),
        "roster-whitespace-repinned": (
            request, b" " + roster, envelope, "broker reply signature failed\n"
        ),
        "signed-frame-whitespace": (
            request, roster, encode_frame(altered_frame), "broker reply signature failed\n"
        ),
        "outer-multiline": (
            request, roster, encode(altered_frame), "invalid signed broker response frame\n"
        ),
    }
    oracle = {}
    projection = (control / "stdout.json").read_bytes()
    for name, (request_bytes, roster_bytes, envelope_bytes, diagnostic) in cases.items():
        assert json.loads(request_bytes) == json.loads(request)
        assert json.loads(roster_bytes) == json.loads(roster)
        assert json.loads(json.loads(envelope_bytes)["frame_json"]) == json.loads(
            json.loads(envelope)["frame_json"]
        )
        directory = output / name
        directory.mkdir()
        inputs = {
            "request.json": request_bytes,
            "roster.json": roster_bytes,
            "envelope.json": envelope_bytes,
        }
        for filename, data in inputs.items():
            (directory / filename).write_bytes(data)
        oracle[name] = {
            "inputs": {filename: digest(data) for filename, data in inputs.items()},
            "exit": 2 if diagnostic else 0,
            "stdout_sha256": digest(b"" if diagnostic else projection),
            "stderr": diagnostic,
        }
    (output / "oracle.json").write_bytes(encode(oracle))


def replay(binary, inputs, oracle_pin, output):
    oracle_bytes = (inputs / "oracle.json").read_bytes()
    assert digest(oracle_bytes) == oracle_pin
    oracle = json.loads(oracle_bytes)
    output.mkdir()
    observed = {}
    for name, expected in oracle.items():
        directory = inputs / name
        pins = expected["inputs"]
        for filename, pin in pins.items():
            assert digest((directory / filename).read_bytes()) == pin
        result = subprocess.run(
            [
                str(binary.resolve()),
                "validate-signed-broker-response-development",
                str(directory / "request.json"),
                pins["request.json"],
                str(directory / "roster.json"),
                pins["roster.json"],
            ],
            input=(directory / "envelope.json").read_bytes(),
            capture_output=True,
            timeout=3,
            check=False,
        )
        observed[name] = {
            "exit": result.returncode,
            "stdout_sha256": digest(result.stdout),
            "stderr": result.stderr.decode(),
        }
    (output / "observed.json").write_bytes(encode(observed))
    for name, expected in oracle.items():
        assert observed[name] == {
            key: expected[key] for key in ("exit", "stdout_sha256", "stderr")
        }, name


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    subcommands = parser.add_subparsers(dest="mode", required=True)
    prepare_command = subcommands.add_parser("prepare")
    prepare_command.add_argument("control", type=Path)
    prepare_command.add_argument("output", type=Path)
    replay_command = subcommands.add_parser("replay")
    replay_command.add_argument("binary", type=Path)
    replay_command.add_argument("inputs", type=Path)
    replay_command.add_argument("oracle_pin")
    replay_command.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.mode == "prepare":
        prepare(args.control, args.output)
    else:
        replay(args.binary, args.inputs, args.oracle_pin, args.output)


if __name__ == "__main__":
    main()

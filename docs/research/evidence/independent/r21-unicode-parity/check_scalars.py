"""Compare the pinned Rust converter against Python JSON on all Unicode scalar values."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys


SOURCE_SHA256 = "28e6d7e93c8280b5f6d7913e61814c853ad28612c11bb5330d2e45417371e63c"


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def make_test(source, directory):
    raw = source.read_bytes()
    if sha(raw) != SOURCE_SHA256:
        raise ValueError("Rust source differs from the reviewed converter")
    text = raw.decode()
    first = text.index("fn legacy_ascii_json(")
    last = text.index("\nfn read_phase(", first)
    function = text[first:last]
    wrapper = """use std::{fmt::Write, io::{Read, Write as IoWrite}};

fn main() {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    std::io::stdout().write_all(legacy_ascii_json(&input).as_bytes()).unwrap();
}

"""
    directory.mkdir()
    harness = directory / "scalar_parity.rs"
    harness.write_text(wrapper + function)
    binary = directory / "scalar-parity"
    compiler = subprocess.run(["rustc", "--edition=2024", "-o", str(binary), str(harness)],
                              check=True, capture_output=True, timeout=20)
    assert not compiler.stdout and not compiler.stderr
    return binary, sha(function.encode())


def main():
    source, directory = map(Path, sys.argv[1:])
    binary, function_pin = make_test(source, directory)
    scalars = "".join(chr(value) for value in range(0x110000) if value < 0xD800 or value > 0xDFFF)
    assert len(scalars) == 1_112_064
    data = {"target": scalars}
    relaxed = json.dumps(data, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
    expected = json.dumps(data, ensure_ascii=True, sort_keys=True, separators=(",", ":")).encode()
    assert json.loads(relaxed) == data
    replays = []
    for _ in range(2):
        result = subprocess.run([str(binary.resolve())], input=relaxed, check=True,
                                capture_output=True, timeout=15)
        assert not result.stderr and result.stdout == expected
        assert result.stdout.isascii() and json.loads(result.stdout)["target"] == scalars
        replays.append({"output_sha256": sha(result.stdout), "exit": result.returncode})
    print(json.dumps({
        "scope": "all Unicode scalar values in one pre-serialized JSON string",
        "rust_source_sha256": SOURCE_SHA256,
        "exact_function_sha256": function_pin,
        "scalar_count": len(scalars),
        "excluded_surrogate_code_points": 2048,
        "input_bytes": len(relaxed),
        "input_sha256": sha(relaxed),
        "expected_output_bytes": len(expected),
        "expected_output_sha256": sha(expected),
        "rustc_exit": 0,
        "replays": replays,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

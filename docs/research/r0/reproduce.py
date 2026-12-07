"""Reproduce the locked archived fixture and inspect its database via sqlite3."""
import argparse
from hashlib import sha256
import os
from pathlib import Path
import platform
import shlex
import subprocess
import sys


ARCHIVE_NAME = "agent-collaboration-rust-source-v0.1.0.tar.gz"
ARCHIVE_SHA256 = "b0593530dd77a4bb95ef83d3c2fdedc7ce563d2a4e119e29afbbfea89ffb61c5"
HERE = Path(__file__).resolve().parent


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def reproduce(output, archive):
    output.mkdir()
    source = output / "agent-collaboration-rust"
    state = source / "fixture-demo.sqlite3"
    env = dict(os.environ, CARGO_TARGET_DIR=str(output / "target"))
    redactions = {
        str(output): "<run>",
        str(archive.parent): "<archive-directory>",
        str(HERE): "<r0>",
        str(Path.home()): "<home>",
    }
    with (output / "commands.log").open("w", encoding="utf-8") as log:
        def write(message):
            for original, replacement in sorted(
                redactions.items(), key=lambda item: -len(item[0])
            ):
                message = message.replace(original, replacement)
            print(message, file=log, flush=True)

        def run(*command, cwd=output, expected_exit=0, stdin=None):
            write(f"[{cwd}] $ {shlex.join(command)}")
            result = subprocess.run(
                command, cwd=cwd, env=env, input=stdin, stdout=subprocess.PIPE,
                stderr=subprocess.PIPE, check=False,
            )
            for stream in (result.stdout, result.stderr):
                if stream:
                    write(stream.decode("utf-8", errors="replace").rstrip())
            write(f"exit={result.returncode}")
            if result.returncode != expected_exit:
                raise RuntimeError(f"Unexpected exit from {command[0]}")
            return result

        def record_hash(path):
            value = digest(path)
            write(f"sha256 {value}  {path}")
            return value

        write(f"platform={platform.system()} {platform.release()} {platform.machine()}")
        write(f"python={platform.python_version()}")
        write(f"CARGO_TARGET_DIR={env['CARGO_TARGET_DIR']}")
        if record_hash(archive) != ARCHIVE_SHA256:
            raise RuntimeError("Archive SHA-256 does not match the protocol")
        run("tar", "-xzf", str(archive))
        for path in sorted(source.rglob("*")):
            if path.is_file():
                record_hash(path)
        run("rustc", "-Vv")
        run("cargo", "-V")
        run("rustfmt", "--version")
        run("cargo", "clippy", "--version")
        run("cc", "--version")
        run("sqlite3", "--version")
        run("cargo", "fmt", "--all", "--", "--check", cwd=source)
        run("cargo", "clippy", "--offline", "--locked", "--all-targets", "--", "-D", "warnings", cwd=source)
        tests = run("cargo", "test", "--offline", "--locked", cwd=source)
        test_text = tests.stdout.decode("utf-8")
        if [line.split(";")[0] for line in test_text.splitlines() if line.startswith("test result:")] != [
            "test result: ok. 0 passed", "test result: ok. 0 passed", "test result: ok. 16 passed",
            "test result: ok. 2 passed", "test result: ok. 0 passed",
        ]:
            raise RuntimeError("Test group sizes differ from V16")
        run("cargo", "build", "--offline", "--locked", "--release", cwd=source)
        binary = output / "target" / "release" / "agent-collaboration-baseline"
        record_hash(binary)
        demo = (str(binary), "demo", "--state", state.name)
        initial = run(*demo, cwd=source)
        if b"artifact replay returned the original receipts, effects=2" not in initial.stdout:
            raise RuntimeError("Missing artifact replay result")
        if b"artifact approval rejected on the other profile" not in initial.stdout:
            raise RuntimeError("Missing cross-profile denial")

        query = HERE / "inspect.sql"
        expected = HERE / "expected.tsv"
        record_hash(query)
        record_hash(expected)
        write(f"Read-only snapshot SQL input is {query}")

        def snapshot(name):
            result = run("sqlite3", "-readonly", "-batch", "-bail", "-tabs", state.name,
                         cwd=source, stdin=query.read_bytes())
            evidence = output / name
            evidence.write_bytes(result.stdout)
            record_hash(evidence)
            if result.stdout != expected.read_bytes():
                raise RuntimeError("SQLite rows differ from the expected ledger")
            return record_hash(state)

        before = snapshot("ledger-before-retry.tsv")
        replay = run(*demo, cwd=source, expected_exit=1)
        if b"File exists" not in replay.stderr:
            raise RuntimeError("CLI retry failed for a reason other than file reuse")
        after = snapshot("ledger-after-retry.tsv")
        if before != after:
            raise RuntimeError("SQLite bytes changed on CLI retry")
        write("R0 acceptance gates passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="fresh output directory")
    parser.add_argument("--archive", type=Path, default=HERE / ARCHIVE_NAME)
    args = parser.parse_args()
    try:
        reproduce(args.output.resolve(), args.archive.resolve())
    except (OSError, RuntimeError) as failure:
        print(f"R0 stopped. See commands.log when available. {failure}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

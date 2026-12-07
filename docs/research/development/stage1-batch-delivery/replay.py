"""Drive actual inquiry subcommands across the fixed proof-loss cross."""

from pathlib import Path
from time import monotonic
import hashlib
import json
import select
import subprocess
import sys
import tarfile

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

STUDY = Path("docs/research/development")
ARCHIVE = STUDY / "stage1-batch-preparation/first.tar.gz"
ARMS = ("candidate", "schedule_broadcast")
MODES = ("route", "partial_preload", "full_preload")


def encode(data):
    return json.dumps(data, sort_keys=True, separators=(",", ":")).encode()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def save(path, contents):
    path.write_bytes(contents)
    return path


def fixture():
    with tarfile.open(ARCHIVE, "r:gz") as archive:
        def read(name):
            return archive.extractfile("one-batch/" + name).read()

        batch = read("observations/preparation/acquire/batch.json")
        trust = read("observations/preparation/trust.json")
        expected = read("observations/preparation/acquire/stdout.json")
        source = json.loads(read("admitted/source.json"))
        oracle = json.loads(read("admitted/oracle.json"))
    directories, replies, broadcast = {}, {}, {}
    for row in source["processes"]:
        if row["interface"] == "modern_stream":
            start = json.loads(row["startup_json"])
            directory = start["directory_json"].encode()
            assert start["trust_json"].encode() == trust
            directories[json.loads(directory)["id"]] = directory
        elif ".schedule_broadcast." in row["run"]:
            terminal = json.loads(row["terminal_json"])
            root = terminal["case_id"]
            broadcast[root] = terminal["attempts"]
            replies[root] = {}
            for sequence, record in enumerate(row["reads"], 1):
                delivered = json.loads(record["consumed_json"])
                envelope = json.loads(record["envelope_json"])
                routed = json.loads(envelope["frame_json"])
                assert routed["sequence"] == sequence and routed["endpoint"] == broadcast[root][sequence - 1]
                replies[root][routed["endpoint"]] = delivered["route_reply"]
    labels = {row["root"]: row for row in oracle["rows"]}
    closure = [json.loads(row["directory_json"])["id"] for row in json.loads(batch)["rows"]]
    assert len(closure) == 4 and len(labels) == 12
    assert directories.keys() == replies.keys() == broadcast.keys() == labels.keys()
    return batch, trust, expected, directories, replies, broadcast, labels, closure


def prepare(binary, output, batch, trust_path, expected):
    path = save(output / "preparation-input.json", batch)
    request = {"endpoint": "local-batch-preparation", "batch_sha256": digest(batch),
               "trust_sha256": digest(trust_path.read_bytes()), "payer": "candidate"}
    save(output / "preparation-request.json", encode(request) + b"\n")
    result = subprocess.run(
        [str(binary), "prepare-h1-coverage-batch", str(path), request["batch_sha256"],
         str(trust_path), request["trust_sha256"]],
        capture_output=True, timeout=6, check=False,
    )
    save(output / "preparation-stdout.json", result.stdout)
    save(output / "preparation-stderr.log", result.stderr)
    save(output / "preparation-exit.txt", f"{result.returncode}\n".encode())
    assert result.returncode == 0 and not result.stderr and result.stdout == expected
    return json.loads(result.stdout)["rows"]


def run_arm(binary, arm, output, startup, directory_pin, trust_pin, preload_pin, offered):
    deadline = monotonic() + 6
    frames, count = [], 0
    argv = [str(binary), "run-resilient-preloaded-stream-development", arm,
            directory_pin, trust_pin, preload_pin]
    with subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          cwd=output.parent, env={}) as child:
        try:
            child.stdin.write(startup)
            child.stdin.flush()
            while True:
                remaining = deadline - monotonic()
                assert remaining > 0 and select.select([child.stdout], [], [], remaining)[0]
                literal = child.stdout.readline()
                frame = json.loads(literal)
                frames.append({"stdout": literal.decode()})
                if frame["type"] == "finished":
                    terminal = frame
                    break
                count += 1
                assert frame["type"] == "dispatch" and frame["sequence"] == count
                route = frame["route"]
                response = encode({"sequence": count, "route": route, "response": offered[route]}) + b"\n"
                frames.append({"stdin": response.decode()})
                child.stdin.write(response)
                child.stdin.flush()
            tail, stderr = child.communicate(timeout=max(0.01, deadline - monotonic()))
        finally:
            if child.poll() is None:
                child.kill()
                child.wait(timeout=5)
    save(output, encode({"startup": startup.decode(), "frames": frames, "exit": child.returncode,
                         "remaining_stdout": tail.decode(), "stderr": stderr.decode()}) + b"\n")
    assert child.returncode == 0 and not stderr and not tail
    assert count == len(terminal["attempts"])
    actual_routes = [json.loads(row["stdout"])["route"] for row in frames[:-1] if "stdout" in row]
    assert actual_routes == terminal["attempts"]
    return terminal


def profile(binary, output, data, trust_path, mask, erased, mode):
    batch, trust, expected, directories, replies, broadcast, labels, closure = data
    output.mkdir()
    prepared = prepare(binary, output, batch, trust_path, expected)
    assert [row["case_id"] for row in prepared] == closure
    keys = {role: Ed25519PrivateKey.from_private_bytes(bytes([41 + role]) * 32)
            for role in (1, 2, 3) if role != erased}
    paired = {
        row["case_id"]: [{"witness": role,
                          "signature_hex": key.sign(row["prepared"]["statement"].encode()).hex()}
                         for role, key in keys.items()]
        for row in prepared
    }
    positions = {root: index for index, root in enumerate(closure)}
    if mode == "partial_preload":
        startup_proof = {root: paired[root] for root in closure[::2]}
    elif mode == "full_preload":
        startup_proof = paired
    elif mode == "foreign_preload":
        startup_proof = {root: paired[closure[(index + 1) % len(closure)]]
                         for index, root in enumerate(closure)}
    else:
        startup_proof = {}
    attempts = {arm: 0 for arm in ARMS}
    decisions, losses, grant_errors = [], 0, 0
    for root, directory in directories.items():
        preload = encode(startup_proof.get(root, []))
        startup = encode({"schema": "agentcottage.h1.preloaded-stream-development.v1",
                          "directory_json": directory.decode(), "trust_json": trust.decode(),
                          "preloaded_json": preload.decode()}) + b"\n"
        wanted = broadcast[root]
        offered = {route: {**reply, "attachments": []} for route, reply in replies[root].items()}
        if root in positions and mode != "undistributed":
            carrier = wanted[int(bool(mask & (1 << positions[root])))]
            offered[carrier]["attachments"] = paired[root]
        terminals = {}
        for arm in ARMS:
            terminal = run_arm(binary, arm, output / f"{root}-{arm}.json", startup,
                               digest(directory), digest(trust), digest(preload), offered)
            assert terminal["case_id"] == root
            assert terminal["attempts"] == wanted[:len(terminal["attempts"])]
            terminals[arm] = terminal
            attempts[arm] += len(terminal["attempts"])
        candidate, comparator = (terminals[arm] for arm in ARMS)
        label = labels[root]
        assert comparator["attempts"] == wanted and comparator["source"] == label["source"]
        assert comparator["grant"] == label["grant"]
        exact = candidate["source"] == label["source"]
        losses += not exact
        grant_errors += candidate["grant"] != label["grant"]
        checks = [check["verified"] for check in candidate["preloaded_checks"]]
        assert checks == ([mode != "foreign_preload"] * 2 if root in startup_proof else [])
        if root in startup_proof and mode != "foreign_preload":
            assert candidate["relied_on_proof"] and not candidate["attempts"]
        if mode == "undistributed":
            assert not candidate["relied_on_proof"] and candidate["attempts"] == wanted
        decisions.append({"root": root, "exact": exact, "grant": candidate["grant"],
                          "candidate": len(candidate["attempts"]), "broadcast": len(wanted),
                          "verified_startup_witnesses": sum(checks)})
    charged = attempts["candidate"] + 1
    assert attempts["schedule_broadcast"] == 26
    assert losses == grant_errors == 0
    expected_charge = {
        "route": 17 + mask.bit_count(),
        "partial_preload": 15 + (mask & 0b1010).bit_count(),
        "full_preload": 13,
        "foreign_preload": 17 + mask.bit_count(),
        "undistributed": 27,
    }[mode]
    assert charged == expected_charge, (charged, mode, mask)
    return {"mode": mode, "mask": mask, "erased_witness": erased, "charged": charged,
            "preparation": 1, "inquiry": attempts["candidate"], "broadcast": 26,
            "broadcast_if_charged_preparation": 27, "source_exact": len(labels) - losses,
            "paired_source_losses": losses, "grant_errors": grant_errors, "passed": charged <= 18,
            "decisions": decisions}


def main():
    binary = Path(sys.argv[1]).resolve()
    erased = int(sys.argv[2])
    assert erased in (1, 2, 3)
    output = Path(sys.argv[3]).resolve()
    output.mkdir()
    data = fixture()
    trust_path = save(output / "trust.json", data[1])
    probes = [(mask, mode) for mask in range(16) for mode in MODES]
    if erased == 1:
        probes.extend((15, mode) for mode in ("foreign_preload", "undistributed"))
    reports = [profile(binary, output / f"{mask:02}-{mode}", data, trust_path, mask, erased, mode)
               for mask, mode in probes]
    save(output / "profiles.json", encode(reports) + b"\n")
    print(encode({mode: {"profiles": len(rows), "passes": sum(row["passed"] for row in rows),
                         "min_charged": min(row["charged"] for row in rows),
                         "max_charged": max(row["charged"] for row in rows)}
                  for mode in sorted({row["mode"] for row in reports})
                  if (rows := [row for row in reports if row["mode"] == mode])}).decode())


if __name__ == "__main__":
    main()

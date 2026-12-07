"""Observe the Rust inquiry policies with proof assembled inside a route reply."""

import json
import select
import subprocess
import sys
from pathlib import Path
from time import monotonic

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "stage1-batch-delivery"))
from replay import ARMS, Ed25519PrivateKey, digest, encode, fixture, prepare, save


def json_file(path, value):
    save(path, encode(value) + b"\n")


def assemble(binary, root, directory, trust, capture, statement, keys, timeout):
    job = subprocess.run(
        [str(binary), "prepare-h1-coverage", str(directory), digest(directory.read_bytes()),
         str(trust), digest(trust.read_bytes()), str(capture)],
        capture_output=True, timeout=timeout, check=False,
    )
    assert job.returncode == 0 and not job.stderr
    result = json.loads(job.stdout)
    assert result["prepared"] == statement[root]
    assert result["directory_sha256"] == digest(directory.read_bytes())
    signatures = [
        {"witness": role, "signature_hex": key.sign(result["prepared"]["statement"].encode()).hex()}
        for role, key in keys.items()
    ]
    return signatures, {"stdout": job.stdout.decode(), "stderr": job.stderr.decode(), "exit": job.returncode}


def exercise(binary, startup, path, arm, directory, trust, wanted, respond):
    deadline = monotonic() + 8
    argv = [str(binary), "run-resilient-pinned-stream-development", arm,
            digest(directory.read_bytes()), digest(trust.read_bytes())]
    turns = []
    with subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, cwd=path.parent, env={}) as child:
        try:
            child.stdin.write(startup)
            child.stdin.flush()
            while True:
                remaining = deadline - monotonic()
                assert remaining > 0 and select.select([child.stdout], [], [], remaining)[0]
                raw = child.stdout.readline()
                frame = json.loads(raw)
                if frame["type"] == "finished":
                    break
                seq = len(turns) + 1
                assert frame["type"] == "dispatch" and frame["sequence"] == seq
                assert frame["route"] == wanted[seq - 1]
                body, local_result = respond(seq, deadline - monotonic())
                reply = encode({"sequence": seq, "route": frame["route"], "response": body}) + b"\n"
                turns.append({"request": raw.decode(), "reply": reply.decode(), "local_witness": local_result})
                child.stdin.write(reply)
                child.stdin.flush()
            tail, error = child.communicate(timeout=max(0.01, deadline - monotonic()))
        finally:
            if child.poll() is None:
                child.kill()
                child.wait(timeout=5)
    assert child.returncode == 0 and not tail and not error
    assert frame["attempts"] == wanted[:len(turns)] and "preloaded_checks" not in frame
    json_file(path, {"startup": startup.decode(), "turns": turns, "terminal": raw.decode(),
                     "exit": child.returncode, "remaining_stdout": tail.decode(), "stderr": error.decode()})
    return frame, turns


def profile(binary, out, data, inputs, erased, mask, control):
    batch, trust_bytes, expected, directories, receipts, routes, oracle, closure = data
    trust, written_directories, witness_inputs, statements = inputs
    out.mkdir()
    separately_addressed = int(control == "separate")
    if separately_addressed:
        prepare(binary, out, batch, trust, expected)
    keys = {
        role: Ed25519PrivateKey.from_private_bytes(bytes([41 + role]) * 32)
        for role in (1, 2, 3) if role != erased
    }
    carrier = {root: 1 + int(bool(mask & (1 << index))) for index, root in enumerate(closure)}
    rows = []
    for root, raw_directory in directories.items():
        startup = encode({"schema": "agentcottage.h1.pinned-stream-development.v1",
                          "directory_json": raw_directory.decode(), "trust_json": trust_bytes.decode()}) + b"\n"
        directory = written_directories[root]
        wanted = routes[root]

        def respond(sequence, remaining):
            body = {**receipts[root][wanted[sequence - 1]], "attachments": []}
            local = None
            if control != "undistributed" and carrier.get(root) == sequence:
                assert remaining > 0
                witness_directory, capture = witness_inputs[root]
                body["attachments"], local = assemble(
                    binary, root, witness_directory, trust, capture, statements, keys, remaining,
                )
            return body, local

        candidate, first = exercise(binary, startup, out / f"{root}-candidate.json",
                                    ARMS[0], directory, trust, wanted, respond)
        broadcast, second = exercise(binary, startup, out / f"{root}-broadcast.json",
                                     ARMS[1], directory, trust, wanted, respond)
        assert first == second[:len(first)]
        assert broadcast["attempts"] == wanted
        for terminal in (candidate, broadcast):
            assert terminal["case_id"] == root
            assert terminal["source"] == oracle[root]["source"]
            assert terminal["grant"] == oracle[root]["grant"]
        expects_proof = root in carrier and control != "undistributed"
        assert candidate["relied_on_proof"] == expects_proof
        assert [check["witness"] for check in candidate["checks"]] == (list(keys) if expects_proof else [])
        assert all(check["verified"] for check in candidate["checks"])
        rows.append({"root": root, "source": candidate["source"], "grant": candidate["grant"],
                     "candidate": len(first), "broadcast": len(second),
                     "local_witness_operations": sum(turn["local_witness"] is not None for turn in first + second)})
    requests = sum(row["candidate"] for row in rows)
    charged = requests + separately_addressed
    baseline = sum(row["broadcast"] for row in rows)
    assert baseline == 26 and len(rows) == 12
    assert requests == (26 if control == "undistributed" else 16 + mask.bit_count())
    assert (charged <= 18) == (mask.bit_count() <= 2 and control == "inline")
    return {"mask": mask, "erased_witness": erased, "condition": control, "charged": charged,
            "extra_addressed": separately_addressed, "broadcast": baseline, "exact_per_arm": len(rows),
            "paired_source_losses": 0, "inquiry_grant_errors": 0,
            "local_witness_operations": sum(row["local_witness_operations"] for row in rows),
            "budget_pass": charged <= 18, "rows": rows}


def main():
    binary = Path(sys.argv[1]).resolve()
    erased = int(sys.argv[2])
    assert erased in (1, 2, 3)
    out = Path(sys.argv[3]).resolve()
    out.mkdir()
    data = fixture()
    batch, trust_bytes, expected, directories, _, _, _, closure = data
    trust = save(out / "trust.json", trust_bytes)
    written = {root: save(out / f"{root}-directory.json", raw) for root, raw in directories.items()}
    witness_inputs = {}
    for root, entry in zip(closure, json.loads(batch)["rows"], strict=True):
        launch = json.loads(directories[root])
        witness = json.loads(entry["directory_json"])
        # The archived witness CLI uses the full Case with neutral effect fields.
        launch.update(coverage=None, observer_fault="none", false_claim_day=None)
        for route in launch["routes"]:
            route["receipt"] = None
        assert witness == launch
        witness_inputs[root] = (
            save(out / f"{root}-witness-directory.json", entry["directory_json"].encode()),
            save(out / f"{root}-capture.json", entry["capture_json"].encode()),
        )
    statements = {row["case_id"]: row["prepared"] for row in json.loads(expected)["rows"]}
    probes = [(mask, "inline") for mask in range(16)]
    if erased == 1:
        probes.extend([(3, "separate"), (3, "undistributed")])
    reports = [profile(binary, out / f"{mask:02}-{mode}", data, (trust, written, witness_inputs, statements),
                       erased, mask, mode) for mask, mode in probes]
    json_file(out / "profiles.json", reports)
    print(encode({"erased_witness": erased, "profiles": len(reports),
                  "passes": sum(row["budget_pass"] for row in reports)}).decode())


if __name__ == "__main__":
    main()

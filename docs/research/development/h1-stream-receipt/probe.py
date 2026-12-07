"""Check explicit null and omitted receipt fields at the compiled development CLI."""

import hashlib
import json
import subprocess
import sys
from pathlib import Path


def main():
    binary = Path(sys.argv[1]).resolve()
    fixtures = Path("docs/research/development/h1-signed")
    directory = json.loads((fixtures / "signed.fixture.json").read_bytes())["rows"][0]["case"]
    trust = (fixtures / "trust.fixture.json").read_bytes()
    for field in ("stratum", "coverage", "observer_fault", "false_claim_day"):
        del directory[field]
    for route in directory["routes"]:
        del route["receipt"]
    startup = {
        "schema": "agentcottage.h1.stream-development.v1",
        "arm": "candidate",
        "directory": directory,
        "trust_json": trust.decode(),
        "trust_sha256": hashlib.sha256(trust).hexdigest(),
    }
    empty_reply = {"status": "delivered", "receipt": None, "attachments": []}
    replies = [
        {"sequence": ordinal, "route": route["id"], "response": empty_reply.copy()}
        for ordinal, route in enumerate(directory["routes"], 1)
    ]
    records = {}
    for mode in ("explicit_null", "omitted"):
        if mode == "omitted":
            del replies[0]["response"]["receipt"]
        tape = "".join(json.dumps(frame) + "\n" for frame in [startup, *replies])
        result = subprocess.run(
            [str(binary), "run-resilient-stream-development"],
            input=tape, text=True, capture_output=True, timeout=5, check=False,
        )
        frames = [json.loads(line) for line in result.stdout.splitlines()]
        records[mode] = {"exit": result.returncode, "frames": frames, "stderr": result.stderr.strip()}
    explicit = records["explicit_null"]
    omitted = records["omitted"]
    assert explicit["exit"] == 0 and explicit["stderr"] == ""
    assert [frame["type"] for frame in explicit["frames"]] == ["dispatch"] * 4 + ["finished"]
    assert explicit["frames"][-1]["source"]["day"] == 80
    assert omitted == {
        "exit": 2, "frames": explicit["frames"][:1], "stderr": "invalid reply frame"
    }
    print(json.dumps(records, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

"""Reproduce the independent review's two broker-adapter findings."""

import importlib.util
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory


archive, binary = [Path(value).resolve() for value in sys.argv[1:]]
spec = importlib.util.spec_from_file_location(
    "fixture_broker", archive / "docs/research/development/h1-stream/broker-fixture.py"
)
broker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(broker)
signed = archive / "docs/research/development/h1-signed"
row = json.loads((signed / "signed.fixture.json").read_bytes())["rows"][0]
trust = (signed / "trust.fixture.json").read_bytes()
case = row["case"]
case["routes"][1]["receipt"] = None
start = broker.startup(case, trust, "candidate")
replies = broker.route_replies(case, {})
second = case["routes"][1]["id"]
assert replies[second] == {"status": "delivered", "receipt": None, "attachments": []}

with TemporaryDirectory(prefix="agentcottage-broker-review.") as folder:
    directory = Path(folder)
    path = directory / "synthetic-replies.json"
    command = [binary, "run-resilient-stream-development"]

    def transact(responses):
        path.write_text(json.dumps(responses))
        return broker.transact(command, directory, start, path)

    silent = transact(replies)
    assert silent["finished"]["source"] == {"disposition": "select", "day": 80}
    assert len(silent["contacts"]) == 4
    unavailable = transact({**replies, second: {"status": "unavailable"}})
    assert unavailable["finished"]["source"] == {"disposition": "abstain_missing"}
    del replies[second]
    try:
        transact(replies)
    except KeyError as error:
        assert error.args == (second,)
        missing = {"error": "KeyError", "route": second, "transcript_returned": False}
    else:
        raise AssertionError("expected missing second-route entry to raise")

print(json.dumps({"legacy_silent": silent, "explicit_unavailable": unavailable,
                  "missing_entry": missing}, indent=2, sort_keys=True))

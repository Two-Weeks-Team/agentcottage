"""Replay configured absence, projected uncertainty and missing fixture input."""

import copy
import importlib.util
import json
import sys
import tempfile
from pathlib import Path


def main():
    broker_path = Path("docs/research/development/h1-stream/broker-fixture.py")
    spec = importlib.util.spec_from_file_location("broker_fixture", broker_path)
    broker = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(broker)
    binary = Path(sys.argv[1]).resolve()
    case = json.loads((broker.SIGNED / "signed.fixture.json").read_bytes())["rows"][0]["case"]
    trust = (broker.SIGNED / "trust.fixture.json").read_bytes()
    start = broker.startup(case, trust, "candidate")
    command = [str(binary), "run-resilient-stream-development"]
    normal = broker.route_replies(case, {})
    explicit_empty = copy.deepcopy(normal)
    explicit_empty["normal-1"] = {"status": "delivered", "receipt": None, "attachments": []}
    bare_null = copy.deepcopy(case)
    bare_null["routes"][0]["receipt"] = None
    unrecorded = {route: reply for route, reply in normal.items() if route != "normal-1"}
    explicitly_unavailable = copy.deepcopy(normal)
    explicitly_unavailable["normal-1"] = {"status": "unavailable"}
    cases = {
        "explicit_empty": explicit_empty,
        "bare_null_projection": broker.route_replies(bare_null, {}),
        "unrecorded_route": unrecorded,
        "explicitly_unavailable": explicitly_unavailable,
    }
    results = {}
    with tempfile.TemporaryDirectory(prefix="agentcottage-broker-receipt.") as directory:
        root = Path(directory)
        child = root / "candidate"
        child.mkdir()
        for name, replies in cases.items():
            fixture = root / name
            fixture.write_text(json.dumps(replies), encoding="utf-8")
            results[name] = broker.transact(command, child, start, fixture)
    print(json.dumps(results, indent=2, sort_keys=True))
    complete = results["explicit_empty"]
    assert complete["exit"] == 0 and complete["finished"]["source"]["day"] == 80
    for name in ("bare_null_projection", "unrecorded_route", "explicitly_unavailable"):
        observed = results[name]
        assert observed["exit"] == 0 and not observed["stderr"], name
        assert observed["contacts"] == complete["contacts"], name
        assert observed["finished"]["source"] == {"disposition": "abstain_missing"}, name
        assert observed["finished"]["unavailable"] == ["normal-1"], name
    assert results["unrecorded_route"]["missing_reply_routes"] == ["normal-1"]
    assert "missing_reply_routes" not in results["explicitly_unavailable"]


if __name__ == "__main__":
    main()

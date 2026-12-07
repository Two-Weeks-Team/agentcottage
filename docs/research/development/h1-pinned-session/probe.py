"""Exercise the independently pinned startup and actual streamed dispatches."""

import copy
import hashlib
import importlib.util
import json
import shutil
import sys
import tempfile
from pathlib import Path


def digest(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def main():
    broker_file = Path("docs/research/development/h1-stream/broker-fixture.py")
    spec = importlib.util.spec_from_file_location("pinned_session_broker", broker_file)
    broker = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(broker)
    binary = Path(sys.argv[1]).resolve()
    fixture = json.loads((broker.SIGNED / "signed.fixture.json").read_bytes())["rows"][0]
    trust = (broker.SIGNED / "trust.fixture.json").read_bytes()
    public = broker.startup(fixture["case"], trust, "candidate")["directory"]
    directory_bytes = json.dumps(public, sort_keys=True, separators=(",", ":"))
    frame = {
        "schema": "agentcottage.h1.pinned-stream-development.v1",
        "directory_json": directory_bytes,
        "trust_json": trust.decode("utf-8"),
    }
    pins = {"directory": digest(directory_bytes), "trust": digest(frame["trust_json"])}
    replies = broker.route_replies(fixture["case"], fixture["relays"])
    replies["normal-3"]["receipt"].update(revision=2, day=81)
    unavailable = copy.deepcopy(replies)
    unavailable["normal-3"] = {"status": "unavailable"}
    altered_public = copy.deepcopy(public)
    altered_public["routes"][2]["reachable"] = False
    altered_directory = dict(frame, directory_json=json.dumps(altered_public, sort_keys=True))
    replaced_trust = dict(frame, trust_json=frame["trust_json"] + "\n")

    with tempfile.TemporaryDirectory(prefix="agentcottage-pinned-session.") as tmp:
        root = Path(tmp).resolve()
        (root / "candidate").mkdir()
        private = root / "broker-private"
        private.mkdir()
        executable = root / "runner"
        shutil.copy2(binary, executable)
        sandbox_prefix = broker.child_sandbox(root, executable)[:-1]

        def run(name, arm, delivered, wire=frame):
            path = private / name
            path.write_text(json.dumps(delivered), encoding="utf-8")
            command = [
                *sandbox_prefix, "run-resilient-pinned-stream-development",
                arm, pins["directory"], pins["trust"],
            ]
            authorized = {"directory": public, "arm": arm}
            return broker.transact(command, root / "candidate", authorized, path, wire_start=wire)

        observed = {
            "candidate": run("candidate", "candidate", replies),
            "scheduled_governing_reply": run("broadcast", "schedule_broadcast", replies),
            "scheduled_unavailable_reply": run("unavailable", "schedule_broadcast", unavailable),
            "altered_reachability": run("directory-change", "schedule_broadcast", replies, altered_directory),
            "replaced_trust": run("trust-change", "candidate", replies, replaced_trust),
            "broker_arm_override": run("arm-override", "schedule_broadcast", replies, dict(frame, arm="candidate")),
        }
    assert observed["candidate"]["exit"] == 0
    assert observed["candidate"]["finished"]["source"]["day"] == 80
    assert len(observed["candidate"]["contacts"]) == 2
    complete = observed["scheduled_governing_reply"]
    assert complete["exit"] == 0 and complete["finished"]["source"]["day"] == 81
    assert len(complete["contacts"]) == 4
    missing = observed["scheduled_unavailable_reply"]
    assert missing["exit"] == 0 and missing["finished"]["source"] == {"disposition": "abstain_missing"}
    assert missing["contacts"] == complete["contacts"]
    assert missing["finished"]["unavailable"] == ["normal-3"]
    for name, reason in {
        "altered_reachability": "public directory does not match the launcher pin",
        "replaced_trust": "coverage trust manifest does not match its pinned SHA-256",
        "broker_arm_override": "invalid pinned start frame",
    }.items():
        assert observed[name] == {"contacts": [], "finished": None, "exit": 2, "stderr": reason}
    print(json.dumps({"launcher_pins": pins, "runs": observed}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

"""Reconcile one observed child stream with an independently pinned fixture offer."""

from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile


class EvidenceMismatch(ValueError):
    pass


def require(condition, finding):
    if not condition:
        raise EvidenceMismatch(finding)


def digest(data):
    return sha256(data).hexdigest()


def verify(archive_path, capture_path, capture_pin):
    contract = json.loads(Path(__file__).with_name("contract.json").read_bytes())
    raw = capture_path.read_bytes()
    require(digest(raw) == capture_pin, "capture digest differs")
    capture = json.loads(raw)
    require(capture["run"] == contract["run"] and capture["scope"] == contract["scope"], "run binding differs")
    require(capture["executable_sha256"] == contract["binary_sha256"], "launch binary differs")
    require(capture["driver_sha256"] == contract["driver_sha256"], "launch adapter differs")
    child = capture.get("child")
    require(isinstance(child, dict), "literal child receipt missing")

    require(digest(archive_path.read_bytes()) == contract["archive_sha256"], "broker archive differs")
    root = contract["archive_case"]
    with tarfile.open(archive_path) as archive:
        baseline_raw = archive.extractfile(f"{root}/schedule_broadcast.json").read()
        broker_raw = archive.extractfile(f"{root}/contact-log.json").read()
    require(digest(baseline_raw) == contract["prior_stream_sha256"], "startup pin differs")
    require(digest(broker_raw) == contract["prior_contact_log_sha256"], "contact pin differs")
    baseline = json.loads(baseline_raw)
    contacts = json.loads(broker_raw)["schedule_broadcast"]

    startup = child.get("startup")
    require(startup == baseline["startup"], "proof-free startup differs")
    start = json.loads(startup)
    require(start.keys() == {"schema", "directory_json", "trust_json"}, "proof-free startup differs")
    argv = ["run-resilient-pinned-stream-development", contract["policy"],
            digest(start["directory_json"].encode()), digest(start["trust_json"].encode())]
    require(capture["argv_tail"] == argv, "launch arguments differ")

    turns = child["turns"]
    require(len(turns) == len(contacts) == len(contract["routes"]), "contact count differs")
    accepted = []
    for ordinal, (turn, contact, endpoint, pin) in enumerate(zip(
        turns, contacts, contract["routes"], contract["observed_reply_sha256"], strict=True,
    ), 1):
        request = json.loads(turn["request"])
        reply = json.loads(turn["reply"])
        require(request == {"type": "dispatch", "sequence": ordinal, "route": endpoint}
                and reply["sequence"] == ordinal and reply["route"] == contact["endpoint"] == endpoint,
                "dispatch binding differs")
        require(turn["reply"] == contact["offered_json"] and digest(turn["reply"].encode()) == pin,
                "literal reply differs")
        require(contact["offered_sha256"] == pin and contact["outcome"] == "delivered", "contact pin differs")
        accepted.append({"ordinal": ordinal, "endpoint": endpoint, "received_sha256": pin})

    require(child.get("terminal") == baseline["terminal"] and child.get("exit") == 0
            and child.get("remaining_stdout") == child.get("stderr") == "", "terminal observation differs")
    return {"run": contract["run"], "scope": contract["scope"], "capture_sha256": capture_pin,
            "broker_archive_sha256": contract["archive_sha256"], "verified_replies": accepted,
            "observed_child_inputs": len(accepted), "charged_reached_requests": len(contacts),
            "independent_comparator_credit": 0}


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit("usage: verify.py BROKER_ARCHIVE CAPTURE CAPTURE_SHA256")
    try:
        report = verify(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3])
    except EvidenceMismatch as error:
        print(error, file=sys.stderr)
        sys.exit(2)
    except (AttributeError, KeyError, OSError, TypeError, ValueError, tarfile.TarError):
        print("malformed capture or fixture", file=sys.stderr)
        sys.exit(2)
    print(json.dumps(report, sort_keys=True))

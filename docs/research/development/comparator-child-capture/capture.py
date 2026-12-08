"""Launch the designated schedule process and retain its reached fixture inputs."""

from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tarfile


HERE = Path(__file__).resolve().parent


def digest(data):
    return sha256(data).hexdigest()


def capture(repo, binary, archive_path, output):
    contract = json.loads((HERE / "contract.json").read_bytes())
    binary_pin = digest(binary.read_bytes())
    assert binary_pin == contract["binary_sha256"]
    assert digest(archive_path.read_bytes()) == contract["archive_sha256"]
    output.mkdir()
    for lane, pin_key in (("h1-inline-relay", "driver_sha256"), ("stage1-batch-delivery", "driver_helper_sha256")):
        obj = f"{contract['driver_source']}:docs/research/development/{lane}/replay.py"
        raw = subprocess.run(["git", "-C", str(repo), "show", obj], check=True, capture_output=True, timeout=5).stdout
        assert digest(raw) == contract[pin_key]
        (output / lane).mkdir()
        (output / lane / "replay.py").write_bytes(raw)

    path = output / "h1-inline-relay/replay.py"
    spec = importlib.util.spec_from_file_location("stream_driver", path)
    driver = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(driver)
    with tarfile.open(archive_path) as archive:
        prior_stream = archive.extractfile(f"{contract['archive_case']}/schedule_broadcast.json").read()
        prior_contacts = archive.extractfile(f"{contract['archive_case']}/contact-log.json").read()
    assert digest(prior_stream) == contract["prior_stream_sha256"]
    assert digest(prior_contacts) == contract["prior_contact_log_sha256"]
    offers = json.loads(prior_contacts)["schedule_broadcast"]
    assert [offer["endpoint"] for offer in offers] == contract["routes"]
    startup = json.loads(prior_stream)["startup"]
    start = json.loads(startup)
    directory, trust = output / "directory.json", output / "trust.json"
    directory.write_bytes(start["directory_json"].encode())
    trust.write_bytes(start["trust_json"].encode())

    def respond(sequence, remaining):
        assert remaining > 0
        frame = offers[sequence - 1]["offered_json"]
        return json.loads(frame)["response"], None

    stream_path = output / "child-stream.json"
    driver.exercise(binary, startup.encode(), stream_path, contract["policy"], directory, trust,
                    contract["routes"], respond)
    argv = ["run-resilient-pinned-stream-development", contract["policy"],
            digest(directory.read_bytes()), digest(trust.read_bytes())]
    capture = {"run": contract["run"], "scope": contract["scope"], "executable_sha256": binary_pin,
               "driver_sha256": digest(path.read_bytes()), "argv_tail": argv, "child": json.loads(stream_path.read_bytes())}
    (output / "capture.json").write_text(json.dumps(capture, sort_keys=True, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    capture(*(Path(argument).resolve() for argument in sys.argv[1:]))

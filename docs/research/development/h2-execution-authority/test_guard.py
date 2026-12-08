from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest

from guard import execute
from ledger import advance, enroll


ORACLE = json.loads(Path(__file__).with_name("oracle.json").read_bytes())


def encode(data):
    return (json.dumps(data, sort_keys=True, separators=(",", ":")) + "\n").encode()


def inputs():
    worker_file = Path(os.environ["AGENTCOTTAGE_H2_WORKER"]).resolve()
    archive = Path(os.environ["AGENTCOTTAGE_H2_DISCLOSED"]).resolve()
    assert sha256(worker_file.read_bytes()).hexdigest() == ORACLE["worker_sha256"]
    assert sha256(archive.read_bytes()).hexdigest() == ORACLE["inquiry_archive_sha256"]
    spec = importlib.util.spec_from_file_location("disposable_effect_worker", worker_file)
    worker = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(worker)
    with tarfile.open(archive, "r:xz") as raw:
        rows = json.load(raw.extractfile("traces.json"))
    root, = [row for row in rows if row["root"] == "ordinary-0"]
    earlier = root["arms"]["schedule_broadcast"]["inquiry"]
    assert earlier["source"]["day"] == ORACLE["inquiry_day"] and earlier["grant"] == "granted"
    inquiry = {"case": root["startup"]["id"], "source": earlier["source"], "grant": earlier["grant"]}
    return worker_file, worker, inquiry


def prepare(base, name, inquiry, epoch=ORACLE["initial_epoch"]):
    folder = base / name
    folder.mkdir()
    scope = {"case": inquiry["case"], "run": name, "target": f"local:{name}"}
    marker = {"schema": "agentcottage-h2-fixture.json", "scope": scope}
    marker["schema"] = "agentcottage.h2.disposable-fixture.v1"
    (folder / "agentcottage-h2-fixture.json").write_bytes(encode(marker))
    authority = base / f"{name}.sqlite"
    enroll(authority, scope, epoch)
    receipt = encode({"schema": "agentcottage.h2.execution-authority-development.v1", "scope": scope,
                      "inquiry": inquiry, "epoch": epoch})
    return folder, authority, receipt


def observation(worker_file, folder):
    read = subprocess.run([sys.executable, "-B", str(worker_file), "observe"], cwd=folder,
                          capture_output=True, timeout=4, check=True)
    assert not read.stderr
    return json.loads(read.stdout)


class AuthorityBoundary(unittest.TestCase):
    def test_stable_authority_preserves_the_effect(self):
        reader, worker, inquiry = inputs()
        with TemporaryDirectory() as scratch:
            target, authority, receipt = prepare(Path(scratch), "stable", inquiry)
            result = execute(worker, target, authority, receipt, sha256(receipt).hexdigest())
            self.assertTrue(result["started"])
            self.assertEqual(json.loads(observation(reader, target)["bytes"])["day"], ORACLE["inquiry_day"])

    def test_cached_inquiry_after_authority_update_cannot_write(self):
        reader, worker, inquiry = inputs()
        with TemporaryDirectory() as scratch:
            for label, state in (("epoch_advanced", "granted"), ("revoked", "refused"), ("conflicting", "conflicting")):
                with self.subTest(label=label):
                    target, authority, receipt = prepare(Path(scratch), label, inquiry)
                    pin = sha256(receipt).hexdigest()
                    advance(authority, state)
                    result = execute(worker, target, authority, receipt, pin)
                    actual = observation(reader, target)
                    observed_day = None if actual["bytes"] is None else json.loads(actual["bytes"])["day"]
                    self.assertEqual({"grant": result["grant"], "started": result["started"], "observed_day": observed_day},
                                     ORACLE["cases"][label])


if __name__ == "__main__":
    unittest.main()

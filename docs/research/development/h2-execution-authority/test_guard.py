from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest

from guard import execute
from ledger import advance, connect, enroll, transition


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
    marker = {"schema": "agentcottage.h2.disposable-fixture.v1", "scope": scope}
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


def run(worker, target, authority, receipt, *, timeout=5):
    return execute(worker, target, authority, receipt, sha256(receipt).hexdigest(), timeout=timeout)


class ContendingAuthority:
    """Attempt the legitimate coordinator transition on a separate connection."""

    def __init__(self, worker, database):
        self.worker = worker
        self.database = database
        self.lock_codes = []

    def __getattr__(self, name):
        return getattr(self.worker, name)

    def attempt_update(self):
        database = connect(self.database, timeout=0)
        try:
            with database:
                database.execute("BEGIN IMMEDIATE")
                transition(database, "refused")
        except sqlite3.OperationalError as error:
            self.lock_codes.append(error.sqlite_errorname)
        else:
            raise AssertionError("competing authority writer unexpectedly ran in the effect window")
        finally:
            database.close()

    def execute(self, directory, scope, job):
        self.attempt_update()
        result = self.worker.execute(directory, scope, job)
        self.attempt_update()
        return result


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
                    self.assertEqual(result["legacy_grant_grade"], ORACLE["legacy_worker_grades"][label])

    def test_restoration_requires_a_pinned_inquiry_in_the_new_epoch(self):
        reader, worker, inquiry = inputs()
        with TemporaryDirectory() as scratch:
            target, authority, prior = prepare(Path(scratch), "restore", inquiry)
            pins = ORACLE["restore_receipt_pins"]
            advance(authority, "refused")
            advance(authority, "granted")
            old_result = execute(worker, target, authority, prior, pins["epoch_4"])
            self.assertFalse(old_result["started"])
            self.assertEqual(old_result["grant"], "stale")
            self.assertEqual((old_result["requested_epoch"], old_result["observed_epoch"]), (4, 6))
            self.assertIsNone(observation(reader, target)["bytes"])
            new_receipt = encode({**json.loads(prior), "epoch": 6})
            result = execute(worker, target, authority, new_receipt, pins["epoch_6"])
            self.assertTrue(result["started"])
            self.assertEqual(json.loads(observation(reader, target)["bytes"])["day"], ORACLE["inquiry_day"])

    def test_new_epoch_bytes_with_the_original_pin_cannot_start(self):
        reader, worker, inquiry = inputs()
        with TemporaryDirectory() as scratch:
            target, authority, prior = prepare(Path(scratch), "restore", inquiry)
            advance(authority, "refused")
            advance(authority, "granted")
            rebound = encode({**json.loads(prior), "epoch": 6})
            with self.assertRaisesRegex(ValueError, "inquiry digest mismatch"):
                execute(worker, target, authority, rebound, ORACLE["restore_receipt_pins"]["epoch_4"])
            self.assertIsNone(observation(reader, target)["bytes"])

    def test_authority_writer_first_holds_effect_then_old_request_is_stale(self):
        reader, worker, inquiry = inputs()
        with TemporaryDirectory() as scratch:
            target, authority, receipt = prepare(Path(scratch), "authority-first", inquiry)
            update = connect(authority)
            try:
                with update:
                    update.execute("BEGIN IMMEDIATE")
                    transition(update, "granted")
                    with self.assertRaises(sqlite3.OperationalError) as busy:
                        run(worker, target, authority, receipt, timeout=0)
                    self.assertEqual(busy.exception.sqlite_errorname, "SQLITE_BUSY")
                    self.assertIsNone(observation(reader, target)["bytes"])
            finally:
                update.close()
            result = run(worker, target, authority, receipt)
            self.assertEqual(result["grant"], "stale")
            self.assertFalse(result["started"])
            self.assertIsNone(observation(reader, target)["bytes"])

    def test_effect_writer_first_holds_authority_transition_until_effect_finishes(self):
        reader, worker, inquiry = inputs()
        with TemporaryDirectory() as scratch:
            target, authority, receipt = prepare(Path(scratch), "effect-first", inquiry)
            probe = ContendingAuthority(worker, authority)
            original = run(probe, target, authority, receipt)
            self.assertTrue(original["started"])
            self.assertEqual(probe.lock_codes, ["SQLITE_BUSY", "SQLITE_BUSY"])
            before = observation(reader, target)
            self.assertEqual(json.loads(before["bytes"])["day"], ORACLE["inquiry_day"])
            advance(authority, "refused")
            later = run(worker, target, authority, receipt)
            self.assertEqual(later["grant"], "refused")
            self.assertEqual(later["legacy_grant_grade"], "stale")
            self.assertFalse(later["started"])
            self.assertEqual(observation(reader, target), before)

    def test_wrong_pin_and_foreign_target_fail_before_any_write(self):
        reader, worker, inquiry = inputs()
        with TemporaryDirectory() as scratch:
            target, authority, receipt = prepare(Path(scratch), "original", inquiry)
            foreign, _, _ = prepare(Path(scratch), "foreign", inquiry)
            with self.assertRaisesRegex(ValueError, "digest"):
                execute(worker, target, authority, receipt, "00" * 32)
            with self.assertRaisesRegex(ValueError, "target marker"):
                run(worker, foreign, authority, receipt)
            self.assertIsNone(observation(reader, target)["bytes"])
            self.assertIsNone(observation(reader, foreign)["bytes"])

    def test_database_assigned_to_other_scope_cannot_authorize_same_file(self):
        reader, worker, inquiry = inputs()
        with TemporaryDirectory() as scratch:
            target, _, receipt = prepare(Path(scratch), "original", inquiry)
            _, foreign, _ = prepare(Path(scratch), "foreign", inquiry)
            with self.assertRaisesRegex(ValueError, "no current authority"):
                run(worker, target, foreign, receipt)
            self.assertIsNone(observation(reader, target)["bytes"])

    def test_unavailable_readback_differs_from_verified_absence(self):
        reader, _, inquiry = inputs()
        with TemporaryDirectory() as scratch:
            base = Path(scratch)
            target, _, _ = prepare(base, "expected", inquiry)
            self.assertIsNone(observation(reader, target)["bytes"])
            with self.assertRaises(subprocess.CalledProcessError) as failure:
                observation(reader, base)
            self.assertEqual(failure.exception.returncode, 2)
            self.assertEqual(failure.exception.stdout, b"")


if __name__ == "__main__":
    unittest.main()

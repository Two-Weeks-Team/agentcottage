import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

from kit import build, manifest, verify


ARCHIVE = Path(sys.argv.pop(1))


def rehash(folder):
    entries = {path.relative_to(folder).as_posix(): path.read_bytes()
               for path in folder.rglob("*") if path.is_file() and path != folder / "SHA256SUMS"}
    (folder / "SHA256SUMS").write_bytes(manifest(entries))


class OperatorKit(unittest.TestCase):
    def test_exact_payload_contains_twelve_equal_root_frames(self):
        with TemporaryDirectory() as scratch:
            folder = Path(scratch) / "bundle"
            result = build(ARCHIVE, folder)
            verify(folder)
            self.assertEqual((result["released_root_frames"], result["literal_startups_matched"],
                              result["eligible_schedule_routes"], result["independent_comparator_credit"]), (12, 168, 26, 0))
            self.assertEqual(len((folder / "SHA256SUMS").read_bytes().splitlines()), 13)
            self.assertEqual((folder / "startups/public-closure-0.ndjson").read_bytes().count(b"\n"), 1)

    def test_self_consistent_checksums_do_not_admit_replies_or_changed_startup(self):
        for name in ("extra_reply", "changed_directory"):
            with self.subTest(name=name), TemporaryDirectory() as scratch:
                folder = Path(scratch) / "bundle"
                build(ARCHIVE, folder)
                if name == "extra_reply":
                    (folder / "broker-reply.json").write_text('{}\n')
                else:
                    path = folder / "startups/public-closure-0.ndjson"
                    body = json.loads(path.read_bytes())
                    directory = json.loads(body["directory_json"])
                    directory["local"]["day"] = 88
                    body["directory_json"] = json.dumps(directory)
                    path.write_text(json.dumps(body) + "\n")
                rehash(folder)
                with self.assertRaises(ValueError):
                    verify(folder)

    def test_allowlist_and_literal_binding_reject_additional_rehashed_controls(self):
        variants = ("terminal", "label", "policy", "extra_dir", "missing_frame", "reformatted", "changed_trust", "extra_field", "symlink")
        for name in variants:
            with self.subTest(name=name), TemporaryDirectory() as scratch:
                folder = Path(scratch) / "bundle"
                build(ARCHIVE, folder)
                path = folder / "startups/public-closure-0.ndjson"
                if name in ("terminal", "label", "policy"):
                    (folder / f"{name}.json").write_text('{}\n')
                elif name == "extra_dir":
                    (folder / "unapproved").mkdir()
                elif name == "missing_frame":
                    path.unlink()
                elif name == "symlink":
                    outside = Path(scratch) / "outside"
                    path.replace(outside)
                    path.symlink_to(outside)
                else:
                    body = json.loads(path.read_bytes())
                    if name == "changed_trust":
                        trust = json.loads(body["trust_json"])
                        trust["profile"] = "changed"
                        body["trust_json"] = json.dumps(trust)
                    if name == "extra_field":
                        body["coverage"] = None
                    path.write_text(json.dumps(body, indent=2) + "\n")
                rehash(folder)
                with self.assertRaises(ValueError):
                    verify(folder)


if __name__ == "__main__":
    unittest.main()

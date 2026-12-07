"""Record exact release reproduction artifacts from a complete local run."""
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

CANDIDATE = "c5b7638544402635987d62ac5066be60c6259103"
EVIDENCE = "241c8216f6231102e243894a09648a1e51c01117"
FROZEN = "4a54d16c42006f2ffdcbcfb36e419efa0b325f38"
FROZEN_TAG = "c5bff0b55be6e37261740082b231c78c7b152300"
FROZEN_DIGEST = "9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83"
CANDIDATE_LOCK = "010e48fd4b8a6562430fa736158f19bebe289c5766e154782c4ff2ffd83b79a3"
FROZEN_LOCK = "420550061993c7828c58a5bafe691ab953508cd6d07e6ca1dc9659a0a3bbbced"
MANIFEST = "docs/research/development/stage1-composed-admission/SHA256SUMS"
REPLAY = "f7edda166c8b379368b28148622f7509bf72445fc7e5fa8eebaee1733f73efb2"


def artifact(path):
    data = path.read_bytes()
    return {"bytes": len(data), "sha256": sha256(data).hexdigest()}


def hashes(directory):
    return {entry.relative_to(directory).as_posix(): artifact(entry)["sha256"]
            for entry in sorted(directory.rglob("*")) if entry.is_file()}


def main():
    root = Path(sys.argv[1])
    b_path = root / "second-distinct-source/longer-archive"
    release = "release/agentcottage-research"
    binaries = [artifact(root / key / release) for key in ("target-a", "independent-target-b")]
    assert binaries[0] == binaries[1]
    baseline = artifact(root / "target-frozen" / release)
    assert baseline["sha256"] == FROZEN_DIGEST

    reference = hashes(root / "public-reference")
    assert reference == hashes(root / "replay-a") == hashes(root / "replay-b")
    assert reference["summary.json"] == REPLAY
    historical = artifact(root / "frozen/docs/research/evidence/v21/r21-development-traces.json")
    assert artifact(root / "frozen-traces.json") == historical
    assert artifact(root / "A/docs/research/r2/Cargo.lock")["sha256"] == CANDIDATE_LOCK
    assert artifact(b_path / "docs/research/r2/Cargo.lock")["sha256"] == CANDIDATE_LOCK
    assert artifact(root / "frozen/docs/research/r2/Cargo.lock")["sha256"] == FROZEN_LOCK

    tests = (root / "candidate-tests.log").read_text()
    count, = re.findall(r"test result: ok\. (\d+) passed; 0 failed", tests)
    release_outputs = (root / "artifacts.log").read_text()
    uuids = re.findall(r"UUID: ([0-9A-F-]+) \(arm64\)", release_outputs)
    assert len(uuids) == 3 and uuids[0] == uuids[1]
    assert release_outputs.count("valid on disk") == 2
    package = {
        "scope": "same_host_local_arm64_development_build_verification",
        "toolchain": {
            "rust": "1.95.0 (59807616e)", "cargo": "1.95.0 (f2d3ce0bd)",
            "rust_host": "aarch64-apple-darwin", "macos": "27.2 (26B123)",
            "xcode": "27.2 (27B52)", "sdk": "27.2", "linker": "ld-27106.1",
        },
        "candidate": {
            "head": CANDIDATE, "evidence_head": EVIDENCE, "lock_sha256": CANDIDATE_LOCK,
            "code_tree": "87c2db25116688591903d813376294121bafe6a7",
            "binary": binaries[0], "uuid": uuids[0], "byte_identical_builds": 2,
            "strict_local_signature_verified": True, "release_tests": int(count),
            "public_manifest": artifact(b_path / MANIFEST),
            "public_replay_summary_sha256": REPLAY, "public_replay_files": reference,
        },
        "frozen_r21": {
            "head": FROZEN, "signed_tag_object": FROZEN_TAG, "lock_sha256": FROZEN_LOCK,
            "code_tree": "bcc3856e5ad18fac21be8c0cf6fcbffc69f3a5d2",
            "binary": baseline, "uuid": uuids[2], "matches_signed_digest": True,
            "public_legacy_traces": historical,
        },
    }
    print(json.dumps(package, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys


repository = Path(sys.argv[1]).resolve()
head = "aee851c8e3a3714a056a48d5325200a960f596fc"
parent = "7c82ee4c313e171de304106349319daba9c795f8"
released_source = "5a2a4e7c2dd55adeadb7509e448021c6923f308b"
base = "docs/research/development/m2-clock-preflight"
nanoseconds = 1_000_000_000


def git(*args):
    return subprocess.check_output(["git", "-C", repository, *args])


def read(path):
    return git("show", f"{head}:{path}")


assert git("rev-parse", f"{head}^").decode().strip() == parent
git("diff", "--exit-code", released_source, head, "--", "docs/research/m2-rehearsal")
manifest = read(base + "/SHA256SUMS")
pins = dict((path, digest) for digest, path in (row.split(maxsplit=1) for row in manifest.decode().splitlines()))
assert len(pins) == 5
for path, expected in pins.items():
    assert sha256(read(path)).hexdigest() == expected, path

record = json.loads(read(base + "/observation.json"))
anchor = json.loads(read("docs/research/evidence/m2-anchor/orca-worktree.json"))
origin_begin = record["origin_lower_unix_ns"]
origin_end = record["origin_upper_unix_ns"]
receiver_second_start = record["remote_unix_second"] * nanoseconds
lower = receiver_second_start - origin_end
upper = receiver_second_start + nanoseconds - origin_begin
wall = origin_end - origin_begin
monotonic = record["observation_ns"]
assert origin_begin < origin_end and abs(wall - monotonic) < 50_000_000
assert [lower, upper] == record["remote_minus_origin_offset_bound_ns"] == [-490202000, 1956733000]
assert upper - lower == wall + nanoseconds
assert record["paired_head"] == anchor["head"] and record["whole_checkout"] == "clean"
assert all(re.fullmatch(r"[0-9a-f]{64}", pin) for pin in record["raw_sha256"].values())

wire = read("docs/research/m2-rehearsal/src/wire.rs").decode()
assert "request.issued_at > now()?" in wire
assert "receipt.issued_at > now()?" in wire
assert "if now()? >= deadline" in wire
assert "min(issued_at.saturating_add(START_SECONDS))" in wire
assert "const START_SECONDS: u64 = 30;" in wire

# These timestamp pairs are calculated fixtures with a stable wall clock,
# not additional paired observations or an estimate of actual delivery time.
sent = 100 * nanoseconds + 100_000_000
arrival = sent + 25_000_000
checks = []
for label, offset in (("receiver_ahead", upper - 1), ("aligned", 0), ("receiver_behind", lower + 1)):
    remote_issue = (sent + offset) // nanoseconds
    origin_now = arrival // nanoseconds
    origin_issue = sent // nanoseconds
    remote_now = (arrival + offset) // nanoseconds
    checks.append({"condition": label, "offset_ns": offset, "model_delivery_ns": arrival - sent,
                   "request_issue_exceeds_origin_now": remote_issue > origin_now,
                   "origin_receipt_issue_exceeds_receiver_now": origin_issue > remote_now})
assert [(row["request_issue_exceeds_origin_now"], row["origin_receipt_issue_exceeds_receiver_now"])
        for row in checks] == [(True, False), (False, False), (False, True)]

print(json.dumps({
    "scope": "audited sanitized single paired setup observation plus calculated timing examples",
    "evidence_head": head,
    "manifest_sha256": sha256(manifest).hexdigest(),
    "signed_request_implementation": released_source,
    "observed_unix_second": record["remote_unix_second"],
    "origin_bracket_relative_to_receiver_integer_second_ns": [origin_begin - receiver_second_start,
                                                              origin_end - receiver_second_start],
    "receiver_quantization_cell_relative_ns": [0, nanoseconds],
    "clock_offset_interval_ns": [lower, upper],
    "interval_width_ns": upper - lower,
    "wall_duration_ns": wall,
    "monotonic_duration_ns": monotonic,
    "wall_minus_monotonic_ns": wall - monotonic,
    "conditional_timing_examples": checks,
    "fresh_receiver_signed_window_seconds_without_lease_cap": {"lower_exclusive": 29, "upper_inclusive": 30},
    "reported_checkout_head": record["paired_head"],
    "reported_checkout_status": record["whole_checkout"],
    "protected_raw_transcript_accessed": False,
    "actual_start_or_effect_verified": False,
}, indent=2, sort_keys=True))

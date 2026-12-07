"""Reconcile two serialized views of the pinned signed development rehearsal."""

import argparse
import hashlib
import json
import sys
import tarfile
from collections import Counter, defaultdict
from pathlib import Path

ARCHIVE = "adc82288881915d8bd4d4dc0fc00f4d14359f0caf487026d5dbfd857eda9bd4f"
OBSERVATIONS = "330daed0f81bbd9a073914a4d0abb17382945d2e107bbeef1fcc18d452c4e13a"
EVIDENCE_HEAD = "11399d17072849504ce3c9c499000198b1b8e955"
EXPECTED_DISPATCHES = 58
EVENT_FIELDS = ("sequence", "channel", "endpoint", "reply_sha256", "decoder_exit", "outcome")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def reconcile(captured_rows, meter_rows):
    charges = [units for _, _, units in meter_rows]
    if any(type(units) is not int or units != 1 for units in charges):
        raise ValueError("every meter occurrence must charge exactly one contact")
    captured_counts = Counter(captured_rows)
    if captured_counts != Counter(event for _, event, _ in meter_rows):
        raise ValueError("captured and metered attempt multisets differ")

    contexts = defaultdict(set)
    for context, event, _ in meter_rows:
        contexts[event].add(context)
    ambiguous = [event for event, candidates in contexts.items() if len(candidates) > 1]
    return {
        "attempts": len(captured_rows),
        "charges": sum(charges),
        "ambiguous_context_tuples": len(ambiguous),
        "ambiguous_context_occurrences": sum(captured_counts[event] for event in ambiguous),
    }


def read_member(archive, name):
    member = archive.getmember(name)
    if not member.isfile():
        raise ValueError(f"expected regular archival member {name}")
    with archive.extractfile(member) as source:
        return source.read()


def read_dispatches(archive):
    dispatches = []
    for ordinal in range(1, EXPECTED_DISPATCHES + 1):
        prefix = f"paired/dispatches/{ordinal:03d}"
        request_raw = read_member(archive, f"{prefix}-request.json")
        request = json.loads(request_raw)
        envelope = json.loads(read_member(archive, f"{prefix}-input.json"))
        reply = envelope["frame_json"].encode()
        frame = json.loads(reply)
        process = json.loads(read_member(archive, f"{prefix}-process.json"))
        for field in ("scope_sha256", "sequence", "endpoint"):
            if frame[field] != request[field]:
                raise ValueError(f"dispatch {ordinal} response disagrees with its request")
        if process["exit"] == 0 and not process["stderr"]:
            outcome = json.loads(process["stdout"])["outcome"]
        elif process["exit"] == 2 and not process["stdout"]:
            outcome = "invalid"
        else:
            raise ValueError(f"unexpected decoder disposition for dispatch {ordinal}")
        event = (
            request["sequence"], request["channel"], request["endpoint"],
            digest(reply), process["exit"], outcome,
        )
        dispatches.append((ordinal, digest(request_raw), request, event))
    dispatch_files = [member for member in archive.getmembers()
                      if member.isfile() and member.name.startswith("paired/dispatches/")]
    if len(dispatch_files) != 3 * len(dispatches):
        raise ValueError("unexpected extra or repeated signed dispatch records")
    return dispatches


def read_meter(observed):
    for scenario, arms in observed["ordinary"].items():
        for arm, record in arms.items():
            for event in record["meter"]:
                yield ("ordinary", scenario, arm), event
    for scenario, record in observed["registry"].items():
        for event in record["meter"]:
            yield ("registry", scenario, "frozen_selective"), event
    for event in observed["empty_with_carried_proof"]["meter"]:
        yield ("carried_proof", "empty", "candidate"), event


def audit(path):
    if digest(path.read_bytes()) != ARCHIVE:
        raise ValueError("pinned rehearsal archive digest differs")
    with tarfile.open(path, "r:gz") as archive:
        observed_raw = read_member(archive, "paired/observed.json")
        if digest(observed_raw) != OBSERVATIONS:
            raise ValueError("pinned observations digest differs")
        observed = json.loads(observed_raw)
        dispatches = read_dispatches(archive)

    metered = list(read_meter(observed))
    result = reconcile(
        [event for _, _, _, event in dispatches],
        [(context, tuple(row[field] for field in EVENT_FIELDS), row["charged"])
         for context, row in metered],
    )
    slots = defaultdict(list)
    for ordinal, _, request, event in dispatches:
        slot = (request["scope_sha256"], *event[:3])
        slots[slot].append((ordinal, event[3], event[5]))
    slot_details = []
    for slot, entries in sorted(slots.items()):
        if len(entries) > 1:
            slot_details.append({
                "scope_sha256": slot[0],
                "sequence": slot[1],
                "channel": slot[2],
                "endpoint": slot[3],
                "ordinals": [entry[0] for entry in entries],
                "distinct_reply_digests": len({entry[1] for entry in entries}),
                "outcomes": dict(Counter(entry[2] for entry in entries)),
            })
    request_digests = {pin for _, pin, _, _ in dispatches}
    nonces = {request["nonce"] for _, _, request, _ in dispatches}
    if len(request_digests) != result["attempts"] or len(nonces) != result["attempts"]:
        raise ValueError("duplicate request digest or nonce in rehearsal")
    request_fields = {field for _, _, request, _ in dispatches for field in request}
    meter_fields = {field for _, row in metered for field in row}
    return {
        "scope": "public development fixture accounting, no independent transport capture",
        "evidence_head": EVIDENCE_HEAD,
        "archive_sha256": ARCHIVE,
        "paired_observations_sha256": OBSERVATIONS,
        **result,
        "unique_request_digests": len(request_digests),
        "unique_launcher_nonces": len(nonces),
        "request_fields": sorted(request_fields),
        "fixture_meter_fields": sorted(meter_fields),
        "meter_contexts": len({context for context, _ in metered}),
        "scopes": len({slot[0] for slot in slots}),
        "unique_slots": len(slots),
        "repeated_slot_count": len(slot_details),
        "repeated_slot_occurrences": sum(len(slot["ordinals"]) for slot in slot_details),
        "slots_with_distinct_reply_digests": sum(
            slot["distinct_reply_digests"] > 1 for slot in slot_details
        ),
        "slots_with_distinct_outcomes": sum(len(slot["outcomes"]) > 1 for slot in slot_details),
        "dispatch_outcomes": dict(Counter(event[5] for _, _, _, event in dispatches)),
        "repeated_slots": slot_details,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    try:
        result = audit(args.archive)
    except (KeyError, OSError, ValueError, tarfile.TarError) as exc:
        print(exc, file=sys.stderr)
        return 2
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())

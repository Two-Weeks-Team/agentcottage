"""Join pinned synthetic launch and meter records without emitting a study score."""

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

ROLES = (("custody", "assignments"), ("launcher", "attempts"), ("meter", "contacts"))
CONTEXT_FIELDS = ("run", "arm", "condition", "case")
ADDRESS_FIELDS = ("channel", "endpoint")
REQUEST_FIELDS = {"schema", "scope_sha256", "sequence", "nonce", *ADDRESS_FIELDS}
RETRY_FIELDS = ("assignment_id", "phase", *ADDRESS_FIELDS)
DISPOSITIONS = {"delivered", "empty", "timeout", "unrecorded", "refused"}
RETRIABLE = {"timeout", "unrecorded"}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def is_digest(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value) is not None


def unique_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate JSON field")
        result[key] = value
    return result


def load_rows(path, pin, role, records_key):
    data = path.read_bytes()
    if digest(data) != pin:
        raise ValueError(f"{role} pin mismatch")
    document = json.loads(data, object_pairs_hook=unique_keys)
    if document["schema"] != f"agentcottage.{role}-physical-attempt-fixture.v1":
        raise ValueError(f"wrong schema for {role}")
    rows = document[records_key]
    if not isinstance(rows, list):
        raise ValueError(f"expected {role} rows")
    return rows


def keyed(rows, key, category):
    records = {}
    for row in rows:
        identity = row[key]
        if not isinstance(identity, str) or not identity or identity.strip() != identity:
            raise ValueError(f"invalid {category} identifier")
        if identity in records:
            raise ValueError(f"duplicate {category}")
        records[identity] = row
    return records


def fields(row, names):
    return tuple(row[name] for name in names)


def prepare_attempt(launch, assignment, meter):
    context = fields(launch, CONTEXT_FIELDS)
    if any(not isinstance(value, str) or not value for value in context):
        raise ValueError("invalid launch context")
    if context != fields(assignment, CONTEXT_FIELDS):
        raise ValueError("launch context disagrees with custody")
    if launch["phase"] not in {"preparation", "inquiry"}:
        raise ValueError("unexpected launch phase")

    request_raw = launch["request"].encode("utf-8")
    request_sha256 = digest(request_raw)
    if launch["request_sha256"] != request_sha256:
        raise ValueError("launch request digest mismatch")
    request = json.loads(request_raw, object_pairs_hook=unique_keys)
    if request.keys() != REQUEST_FIELDS or request["schema"] != "agentcottage.broker-request-development.v1":
        raise ValueError("unexpected broker request schema")
    if not is_digest(request["scope_sha256"]) or request["scope_sha256"] != assignment["scope_sha256"]:
        raise ValueError("request directory disagrees with custody")

    nonce = request["nonce"]
    sequence = request["sequence"]
    channel, endpoint = fields(request, ADDRESS_FIELDS)
    if (
        not is_digest(nonce)
        or type(sequence) is not int
        or sequence <= 0
        or channel not in {"route", "registry"}
        or not isinstance(endpoint, str)
        or not endpoint
    ):
        raise ValueError("invalid request identity")

    if (
        fields(meter, ADDRESS_FIELDS) != (channel, endpoint)
        or meter["request_sha256"] != request_sha256
        or meter["nonce"] != nonce
    ):
        raise ValueError("meter identity disagrees with launched request")
    if type(meter["units"]) is not int or meter["units"] != 1:
        raise ValueError("each physical attempt must charge exactly one contact")
    if meter["disposition"] not in DISPOSITIONS:
        raise ValueError("unsupported meter disposition")

    return {
        "attempt_id": launch["id"],
        "assignment_id": launch["assignment_id"],
        **dict(zip(CONTEXT_FIELDS, context)),
        "phase": launch["phase"],
        "sequence": sequence,
        "request_sha256": request_sha256,
        "nonce": nonce,
        "channel": channel,
        "endpoint": endpoint,
        "units": meter["units"],
        "disposition": meter["disposition"],
        "retry_of": launch["retry_of"],
    }


def join(assignments, launches, contacts):
    assignments = keyed(assignments, "id", "custody assignment")
    launches = keyed(launches, "id", "launch attempt")
    contacts = keyed(contacts, "attempt_id", "meter attempt")
    if launches.keys() - contacts.keys():
        raise ValueError("missing meter contact for launched attempt")
    if contacts.keys() - launches.keys():
        raise ValueError("meter contact has no launch")

    admitted = {}
    request_pins = set()
    nonces = set()
    retried_attempts = set()
    for attempt_id, launch in launches.items():
        assignment = assignments.get(launch["assignment_id"])
        if assignment is None:
            raise ValueError("launch attempt has no custody assignment")
        attempt = prepare_attempt(launch, assignment, contacts[attempt_id])
        request_pin = attempt["request_sha256"]
        nonce = attempt["nonce"]
        if request_pin in request_pins or nonce in nonces:
            raise ValueError("reused request or nonce")

        retry_of = attempt["retry_of"]
        if retry_of is not None:
            predecessor = admitted.get(retry_of)
            if (
                predecessor is None
                or retry_of in retried_attempts
                or predecessor["disposition"] not in RETRIABLE
                or fields(predecessor, RETRY_FIELDS) != fields(attempt, RETRY_FIELDS)
            ):
                raise ValueError("ineligible retry predecessor")
            retried_attempts.add(retry_of)

        request_pins.add(request_pin)
        nonces.add(nonce)
        admitted[attempt_id] = attempt

    return {
        "scope": "synthetic physical attempt join",
        "matched_attempts": len(admitted),
        "recorded_contacts": sum(attempt["units"] for attempt in admitted.values()),
        "rows": list(admitted.values()),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for role, _ in ROLES:
        parser.add_argument(role, type=Path)
        parser.add_argument(f"{role}_sha256")
    args = parser.parse_args()
    try:
        sources = [
            load_rows(getattr(args, role), getattr(args, f"{role}_sha256"), role, records_key)
            for role, records_key in ROLES
        ]
        report = join(*sources)
    except (AttributeError, KeyError, OSError, TypeError, ValueError) as exc:
        print(f"attempt join denied: {exc}", file=sys.stderr)
        return 2
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""Audit H3 chronology separately from the existing projection and grade."""


FIELDS = {"id", "kind", "assignment_sha256", "subject_sha256", "recorder", "interval_ms"}


def fixture_events(timelines, case, subjects):
    intervals = {**timelines["baseline"], **timelines["alternatives"][case]}
    records = []
    for ident, interval in intervals.items():
        if interval is None:
            continue
        kind = "unblinded" if ident == "extra_unblind" else ident
        records.append({"id": ident, "kind": kind, "assignment_sha256": timelines["assignment_sha256"],
                        "subject_sha256": subjects[kind], "recorder": timelines["recorders"][kind],
                        "interval_ms": interval})
    return records


def verified_intervals(events, expected):
    by_kind = {kind: [] for kind in expected["subjects"]}
    seen = set()
    for event in events:
        if event.keys() != FIELDS or event["kind"] not in by_kind:
            raise ValueError("invalid fixture event fields or phase")
        ident, kind, bounds = event["id"], event["kind"], event["interval_ms"]
        if not isinstance(ident, str) or not ident.strip() or ident in seen:
            raise ValueError("duplicate or invalid occurrence identifier")
        if (event["assignment_sha256"] != expected["assignment_sha256"]
                or event["subject_sha256"] != expected["subjects"][kind]
                or event["recorder"] != expected["recorders"][kind]):
            raise ValueError("assignment, subject or recorder differs")
        if (not isinstance(bounds, list) or len(bounds) != 2
                or any(type(value) is not int or value < 0 for value in bounds) or bounds[0] > bounds[1]):
            raise ValueError("invalid nonnegative integer time interval")
        if by_kind[kind] and kind != "unblinded":
            raise ValueError("multiple occurrences of a non-repeatable fixture phase")
        seen.add(ident)
        by_kind[kind].append(bounds)
    return by_kind


def compare(before, after):
    if not before or not after:
        return "unresolved"
    first = before[0]
    if any(second[1] < first[0] for second in after):
        return "failed"
    if all(first[1] < second[0] for second in after):
        return "verified"
    return "unresolved"


def assess(events, expected):
    phase = verified_intervals(events, expected)
    opening = expected["earliest_work_ms"]
    unblinds = phase["unblinded"]
    checks = {
        "assignment_before_work": compare(phase["assignment_committed"], [[opening, opening]]),
        "queue_before_assessment": compare(phase["blinded_queue_opened"], phase["assessment_sealed"]),
        "assessment_before_unblind": compare(phase["assessment_sealed"], unblinds),
        "enrollment_close_before_unblind": compare(phase["enrollment_closed"], unblinds),
        "single_unblind": {0: "unresolved", 1: "verified"}.get(len(unblinds), "failed"),
    }
    failed = [name for name, grade in checks.items() if grade == "failed"]
    unresolved = [name for name, grade in checks.items() if grade == "unresolved"]
    return {"chronology": "failed" if failed else "inconclusive" if unresolved else "qualified_fixture",
            "failed": failed, "unresolved": unresolved}

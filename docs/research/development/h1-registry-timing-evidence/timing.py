"""Synthetic registry dispatch timing qualification."""


def assess(attempt, clock, send, event, cutoff):
    """Return the disposition, projection, and charge for an observed dispatch."""
    disposition = _disposition(attempt, clock, send, event, cutoff)
    projected_kind = event["kind"] if disposition == "delivered" else None
    return disposition, projected_kind, 1


def _disposition(attempt, clock, send, event, cutoff):
    if type(cutoff) is not int or cutoff <= 0 or not _valid_time(send):
        return "inconsistent"
    if event is None:
        return "unresolved"
    if not isinstance(event, dict) or event.get("attempt") != attempt or not _valid_time(event.get("time")):
        return "inconsistent"
    kind = event.get("kind")
    if kind not in ("claim", "explicit_empty", "close"):
        return "inconsistent"
    if kind == "close" and type(event.get("complete")) is not bool:
        return "inconsistent"
    if not clock or event.get("clock") != clock:
        return "unresolved"

    receive = event["time"]
    earliest_elapsed = receive[0] - send[1]
    latest_elapsed = receive[1] - send[0]
    if latest_elapsed < 0:
        return "inconsistent"
    if earliest_elapsed < 0:
        return "unresolved"
    if kind == "close":
        return "timeout" if event["complete"] and earliest_elapsed >= cutoff else "unresolved"
    if latest_elapsed < cutoff:
        return "delivered"
    if earliest_elapsed >= cutoff:
        return "timeout"
    return "unresolved"


def _valid_time(bounds):
    return (
        isinstance(bounds, list)
        and len(bounds) == 2
        and all(type(point) is int for point in bounds)
        and 0 <= bounds[0] <= bounds[1]
    )

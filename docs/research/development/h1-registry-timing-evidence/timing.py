"""Synthetic registry dispatch timing qualification."""


def assess(attempt, clock, send, event, cutoff):
    if type(cutoff) is not int or cutoff <= 0 or not valid_time(send):
        return "inconsistent", None, 1
    if event is None:
        return "unresolved", None, 1
    if not isinstance(event, dict) or event.get("attempt") != attempt:
        return "inconsistent", None, 1
    if not valid_time(event.get("time")):
        return "inconsistent", None, 1
    kind = event.get("kind")
    if kind not in ("claim", "explicit_empty", "close"):
        return "inconsistent", None, 1
    if kind == "close" and type(event.get("complete")) is not bool:
        return "inconsistent", None, 1
    if event.get("clock") != clock:
        return "unresolved", None, 1

    receive = event["time"]
    earliest_elapsed = receive[0] - send[1]
    latest_elapsed = receive[1] - send[0]
    if latest_elapsed < 0:
        return "inconsistent", None, 1
    if earliest_elapsed < 0:
        return "unresolved", None, 1
    if kind == "close":
        return ("timeout" if event["complete"] and earliest_elapsed >= cutoff else "unresolved"), None, 1
    if latest_elapsed < cutoff:
        return "delivered", kind, 1
    if earliest_elapsed >= cutoff:
        return "timeout", None, 1
    return "unresolved", None, 1


def valid_time(bounds):
    return (
        isinstance(bounds, list)
        and len(bounds) == 2
        and all(type(point) is int for point in bounds)
        and 0 <= bounds[0] <= bounds[1]
    )

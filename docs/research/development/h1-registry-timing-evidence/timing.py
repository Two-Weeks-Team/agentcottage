"""Synthetic registry dispatch timing qualification."""


def assess(attempt, clock, send, event, cutoff):
    receive = event["time"]
    earliest_elapsed = receive[0] - send[1]
    latest_elapsed = receive[1] - send[0]
    if latest_elapsed < 0:
        return "inconsistent", None, 1
    if earliest_elapsed < 0:
        return "unresolved", None, 1
    if latest_elapsed < cutoff:
        return "delivered", event["kind"], 1
    if earliest_elapsed >= cutoff:
        return "timeout", None, 1
    return "unresolved", None, 1

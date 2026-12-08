"""Synthetic registry dispatch timing qualification."""


def assess(attempt, clock, send, event, cutoff):
    elapsed = event["time"][1] - send[0]
    if elapsed < cutoff:
        return "delivered", event["kind"], 1
    return "timeout", None, 1

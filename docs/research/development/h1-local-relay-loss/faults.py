"""Build wire offers separately from the underlying disclosed synthetic truth."""

import json


def fault_offers(base, condition, hidden_update):
    frames = {route: json.loads(raw) for route, raw in base.items()}
    assert len(frames) in (3, 4)
    assert all(frame["response"]["status"] == "delivered" for frame in frames.values())
    truth = {route: dict(frame["response"]["receipt"]) for route, frame in frames.items()}
    first, second, third, *_ = frames
    pair = frames[first]["response"]["attachments"]
    assert [row["witness"] for row in pair] == [2, 3]
    if condition == "attachments_only":
        for route in (first, second):
            frames[route]["response"]["attachments"] = []
    else:
        assert condition in ("two_timeouts", "late_quorum", "hidden_newer")
        for route in (first, second):
            frames[route]["response"] = {"status": "unavailable"}
        if condition == "late_quorum":
            frames[third]["response"]["attachments"] = pair
        if condition == "hidden_newer":
            truth[first].update(hidden_update)
    return {route: json.dumps(frame, separators=(",", ":"), sort_keys=True) + "\n"
            for route, frame in frames.items()}, truth

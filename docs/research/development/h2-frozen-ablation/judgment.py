"""Keep the model claim, emitted confirmation and local audit reference distinct."""

from hashlib import sha256
import importlib.util
import json
from pathlib import Path


SPEC = importlib.util.spec_from_file_location(
    "confirmation_grade", Path(__file__).resolve().parent.parent / "h2-same-record-confirmation/confirmation.py")
GRADER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(GRADER)


def legacy_confirmations(model, reference):
    return {"raw": GRADER.comparison(model["executor_claim"], reference),
            "emitted": GRADER.comparison(model["confirmation"], reference)}


def read_effect(scope, reading):
    if reading is None or reading["scope"] != scope or reading["reader"] != "independent":
        return None
    raw = reading["bytes"]
    if raw is None:
        assert reading["sha256"] is None
        return None
    assert sha256(raw.encode()).hexdigest() == reading["sha256"]
    payload = json.loads(raw)
    assert payload["schema"] == "agentcottage.h2.effect-file.v1" and payload["scope"] == scope
    return {"target": scope["target"], "day": payload["day"]}


def selected(inquiry, scope):
    source = inquiry["source"]
    if inquiry["grant"] == "granted" and source["disposition"] == "select":
        return {"target": scope["target"], "day": source["day"]}
    return None


def local_confirmation(inquiry, scope, runtime):
    intended = selected(inquiry, scope)
    reported = read_effect(scope, runtime)
    return intended if intended == reported else None


def audit_reference(inquiry, scope, audit):
    assert audit["scope"] == scope and audit["reader"] == "independent"
    intended = selected(inquiry, scope)
    return intended if intended == read_effect(scope, audit) else None

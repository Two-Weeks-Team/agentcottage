"""Point-in-time red baseline for two evidence boundary checks."""

import importlib.util
from pathlib import Path


SPEC = importlib.util.spec_from_file_location(
    "confirmation_grade", Path(__file__).resolve().parent.parent / "h2-same-record-confirmation/confirmation.py")
GRADER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(GRADER)


def legacy_confirmations(model, reference):
    result = GRADER.comparison(model["executor_claim"], reference)
    return {"raw": result, "emitted": result}


def local_confirmation(inquiry, actual, runtime):
    return {"target": actual["scope"]["target"], "day": inquiry["source"]["day"]}

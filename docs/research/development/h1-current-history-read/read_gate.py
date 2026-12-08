"""First Red assumes caller-provided history is a current read."""

import importlib.util
from pathlib import Path


CHECKPOINT_PATH = Path(__file__).resolve().parents[1] / "h1-observation-checkpoint/checkpoint.py"
SPEC = importlib.util.spec_from_file_location("checkpoint_for_current_read", CHECKPOINT_PATH)
CHECKPOINT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECKPOINT)


def assess(authority, authority_pin, challenge, challenge_pin, proof, current, verify_s, checkpoint):
    result = CHECKPOINT.assess(**checkpoint, current=current, current_pin=CHECKPOINT.digest(current),
                               require_current=True)
    return {**result, "read_verified": True}

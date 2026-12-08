"""Red baseline that passes the earlier authority snapshot to the old worker."""

from hashlib import sha256
import json
import os


def execute(worker, target_dir, authority_db, receipt, receipt_pin, *, timeout=5):
    if sha256(receipt).hexdigest() != receipt_pin:
        raise ValueError("inquiry digest mismatch")
    ticket = json.loads(receipt)
    scope = ticket["scope"]
    epoch = ticket["epoch"]
    job = {"authority": {"scope": scope, "action": {"granted": True, "conflicting": False,
                                                     "epoch": epoch, "current_epoch": epoch}},
           "inquiry": ticket["inquiry"], "fixture_fault": "none"}
    directory = os.open(target_dir, os.O_RDONLY | os.O_DIRECTORY)
    try:
        result = worker.execute(directory, scope, job)
    finally:
        os.close(directory)
    return {"requested_epoch": epoch, "observed_epoch": epoch, **result}

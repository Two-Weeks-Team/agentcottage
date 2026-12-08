"""Summarize carrier qualification from locally generated, retained replay receipts."""

from hashlib import sha256
import json
from pathlib import Path
import sys


def read(path):
    return json.loads(path.read_bytes())


def receipt(folder, command, expected_exit):
    invocation = read(folder / "invocation.json")
    executable, actual_command, *argv = invocation["argv"]
    if executable != "$BINARY" or actual_command != command or invocation["exit"] != expected_exit:
        raise ValueError("unexpected replay command or exit")
    raw = {}
    for name, pin in zip(argv[::2], argv[1::2], strict=True):
        if Path(name).name != name or name in raw:
            raise ValueError("invalid receipt file inventory")
        content = (folder / name).read_bytes()
        if sha256(content).hexdigest() != pin:
            raise ValueError(f"{name} does not match the invocation pin")
        raw[name] = content
    if (folder / "stderr.log").read_bytes():
        raise ValueError("unexpected receipt diagnostics")
    return raw, read(folder / "stdout.json")


def one_match(rows, purpose):
    if len(rows) != 1:
        raise ValueError(f"expected one {purpose}")
    return rows[0]


def qualify(matrix_folder, composed_folder):
    matrix_inputs, matrix = receipt(matrix_folder, "audit-h1-delivery-sensitivity-development", 0)
    joined_inputs, joined = receipt(composed_folder, "score-h1-h2-crossed-batch-delivery-development", 1)
    if matrix_inputs["oracle.json"] != joined_inputs["oracle.json"]:
        raise ValueError("matrix and crossed oracle differ")
    profile = one_match(json.loads(matrix_inputs["capture.json"])["profiles"], "retained matrix profile")
    joined_plan = json.loads(joined_inputs["joint-plan.json"])
    for name in ("plan", "capture", "transport"):
        raw = joined_inputs[f"delivery-{name}.json"]
        if sha256(raw).hexdigest() != joined_plan[f"delivery_{name}_sha256"]:
            raise ValueError(f"delivery {name} does not match the joint-plan pin")
        if profile[name] != json.loads(raw):
            raise ValueError(f"matrix and crossed score used a different delivery {name}")
    profile_key = profile["key"]
    cell = one_match([row for row in joined["report"]["cells"] if row["arms"]], "crossed result with arms")
    if any(profile_key[field] != cell["key"][field] for field in ("mask", "erased_witness")):
        raise ValueError("matrix and crossed delivery assignment differ")
    matched = one_match([row for row in matrix["profiles"] if row["key"] == profile_key],
                        "result for the assigned matrix key")
    if matrix["primary_profiles_counted"] != 0 or matched["status"] not in {"admitted", "withheld"}:
        raise ValueError("invalid local sensitivity disposition")
    allowed = matched["status"] == "admitted"
    return {"scope": "local_development_receipt_qualification", "key": cell["key"],
            "condition": matched["status"], "condition_issue": matched.get("issue"),
            "origin_issue": joined["delivery"].get("issue"),
            "raw_disposition": cell["disposition"], "disposition": cell["disposition"] if allowed else "inconclusive",
            "comparisons": len(cell["compared"]) if allowed else 0, "empirical_primary_credit": 0,
            "physical_attempts": joined["coverage"]["confirmed_attempts"], "h2_assigned": joined["joint"]["assigned"]}


if __name__ == "__main__":
    print(json.dumps(qualify(*(Path(value) for value in sys.argv[1:])), sort_keys=True))

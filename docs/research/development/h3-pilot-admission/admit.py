"""First Red models admission by the already verified H3 plan structure."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import tempfile


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(value):
    return sha256(value).hexdigest()


def checked_structure(binary, plan, pins):
    executable = binary.read_bytes()
    if digest(executable) != pins["release_sha256"] or digest(plan) != pins["plan_sha256"]:
        raise ValueError("binary or disclosed plan differs from its fixture pin")
    with tempfile.TemporaryDirectory(prefix="agentcottage-h3-structure-") as folder:
        root = Path(folder)
        local_binary = root / "agentcottage-h3-feasibility"
        local_plan = root / "plan.json"
        local_binary.write_bytes(executable)
        local_binary.chmod(0o700)
        local_plan.write_bytes(plan)
        run = subprocess.run([str(local_binary), "verify-plan", str(local_plan), pins["plan_sha256"]],
                             capture_output=True, text=True, timeout=12, check=True)
    result = json.loads(run.stdout)
    if (result["scope"] != "feasibility_assignment_structure" or result["assignment_sha256"] != pins["plan_sha256"]
            or result["cohort_id"] != pins["authority"]["cohort_id"]):
        raise ValueError("locked structure output differs from the fixture scope")
    return result


def assess(plan, structure, pins, enrollment, scope):
    return {
        "admission": "qualified_fixture", "blocks": structure["matched_blocks"],
        "episodes": structure["assigned_episodes"], "slots": structure["assigned_cases"], "issues": [],
        "operating_authorization_verified": 0, "empirical_episodes_admitted": 0, "real_starts_requested": 0,
    }

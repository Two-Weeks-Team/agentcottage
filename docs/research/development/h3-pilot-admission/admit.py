"""Verify modeled H3 eligibility against the exact disclosed locked plan."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import tempfile

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


DOMAIN = "agentcottage.development.h3-pilot-admission.v1"
COMMITMENT_FIELDS = ("roster_commitment_ref", "assignment_commitment_ref", "rules_ref", "cost_basis_ref")
ENROLLMENT_REFERENCE_FIELDS = ("consent_ref", "authority_ref", "qualification_ref")
SCOPE_REFERENCES = ("evaluation_scope_ref", "time_scope_ref", "cost_scope_ref")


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


def nonempty(value):
    return isinstance(value, str) and bool(value.strip())


def verified_statement(payload, role, pins, first_start, issues):
    label = "enrollment" if role == "enrollment_steward" else "scope"
    try:
        raw = json.loads(payload)
        if not isinstance(raw, dict) or raw.keys() != {"statement", "signature"} or canonical(raw) != payload:
            raise ValueError("invalid canonical receipt")
        statement = raw["statement"]
        if not isinstance(statement, dict) or statement.keys() != {
            "domain", "role", "plan_sha256", "cohort_id", "phase", "frozen_at_ms", "body"
        } or not isinstance(statement["body"], dict):
            raise ValueError("invalid claim envelope")
        key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(pins["authority"]["role_public_keys"][role]))
        key.verify(bytes.fromhex(raw["signature"]), canonical(statement))
    except InvalidSignature:
        issues.add(f"{label}_signature_invalid")
        return None
    except (KeyError, TypeError, ValueError):
        issues.add(f"{label}_structure_invalid")
        return None
    if ((statement["domain"], statement["role"], statement["plan_sha256"], statement["cohort_id"], statement["phase"])
            != (DOMAIN, role, pins["plan_sha256"], pins["authority"]["cohort_id"], "feasibility")):
        issues.add(f"{label}_binding_mismatch")
        return None
    if type(statement["frozen_at_ms"]) is not int or not 0 <= statement["frozen_at_ms"] < first_start:
        issues.add(f"late_{label}_commitment")
    if statement["body"].get("subject_namespace") != pins["authority"]["subject_namespace"]:
        issues.add(f"{label}_namespace_mismatch")
        return None
    return statement["body"]


def valid_withdrawal_time(value):
    return type(value) is int and value >= 0


def retain_withdrawal(row, assigned, issues):
    if not isinstance(row, dict) or not nonempty(row.get("episode")) or not nonempty(row.get("subject")):
        return
    if row["episode"] not in assigned:
        return
    episode, block = assigned[row["episode"]]
    withdrawn = row.get("withdrawn_at_ms")
    if (row.get("operator") == episode["operator_id"] and valid_withdrawal_time(withdrawn)
            and withdrawn < block["window_end_unix_ms"]):
        issues.add("known_withdrawal")


def validate_enrollment(body, assigned, issues):
    verified, subjects = set(), set()
    rows = body.get("rows")
    if not isinstance(rows, list):
        issues.add("enrollment_structure_invalid")
        return subjects
    for row in rows:
        retain_withdrawal(row, assigned, issues)
        if (not isinstance(row, dict)
                or not all(nonempty(row.get(key)) for key in ("episode", "operator", "subject", *ENROLLMENT_REFERENCE_FIELDS))
                or any(type(row.get(key)) is not int for key in ("valid_from_ms", "valid_until_ms"))
                or "withdrawn_at_ms" not in row
                or (row["withdrawn_at_ms"] is not None and not valid_withdrawal_time(row["withdrawn_at_ms"]))):
            issues.add("enrollment_structure_invalid")
            continue
        episode_id = row["episode"]
        if episode_id not in assigned:
            issues.add("unexpected_enrollment")
            continue
        if episode_id in verified:
            issues.add("duplicate_enrollment")
        verified.add(episode_id)
        episode, block = assigned[episode_id]
        if row["operator"] != episode["operator_id"] or any(row[key] != episode[key] for key in ENROLLMENT_REFERENCE_FIELDS):
            issues.add("enrollment_reference_mismatch")
        if row["subject"] in subjects:
            issues.add("duplicate_subject")
        subjects.add(row["subject"])
        if not row["valid_from_ms"] <= block["window_start_unix_ms"] < block["window_end_unix_ms"] <= row["valid_until_ms"]:
            issues.add("enrollment_window_uncovered")
    if assigned.keys() - verified:
        issues.add("missing_enrollment")
    return subjects


def validate_scope(body, plan, first, last, assigned, subjects, issues):
    if body.get("history") != plan["common_history"] or body.get("currency") != plan["currency"]:
        issues.add("history_or_currency_mismatch")
    if body.get("commitments") != {key: plan[key] for key in COMMITMENT_FIELDS}:
        issues.add("scope_commitments_mismatch")
    if any(not nonempty(body.get(key)) for key in SCOPE_REFERENCES):
        issues.add("missing_independent_evidence_ref")
    start, end = body.get("window_start_ms"), body.get("window_end_ms")
    if any(type(value) is not int for value in (start, end)) or not 0 <= start <= first < last <= end:
        issues.add("scope_window_uncovered")
    costs = sum(episode["cost_bound_minor"] for episode, _ in assigned.values())
    active = sum(episode["active_bound_ms"] for episode, _ in assigned.values())
    caps = (body.get("max_total_active_ms"), body.get("max_total_cost_minor"))
    if any(type(value) is not int for value in caps) or caps[0] < active or caps[1] < costs:
        issues.add("plan_exceeds_scope_budget")
    roles = body.get("roles")
    if (not isinstance(roles, dict) or roles.keys() != {"coordinator", "evaluator", "recorder"}
            or any(not nonempty(value) for value in roles.values())
            or body.get("coordinator_alias") != plan["coordinator_id"]):
        issues.add("role_scope_unverified")
    elif len(set(roles.values())) != len(roles) or subjects.intersection(roles.values()):
        issues.add("role_subject_collision")


def assess(plan_bytes, structure, pins, enrollment, scope):
    result = {
        "admission": "withheld", "blocks": structure["matched_blocks"], "episodes": structure["assigned_episodes"],
        "slots": structure["assigned_cases"], "operating_authorization_verified": 0,
        "empirical_episodes_admitted": 0, "real_starts_requested": 0,
    }
    if digest(plan_bytes) != structure["assignment_sha256"] or digest(plan_bytes) != pins["plan_sha256"]:
        return {**result, "issues": ["plan_binding_mismatch"]}
    plan = json.loads(plan_bytes)
    blocks = plan["blocks"]
    assigned = {episode["id"]: (episode, block) for block in blocks for episode in block["episodes"]}
    slots = sum(len(block["cases"]) * len(block["episodes"]) for block in blocks)
    if (len(blocks), len(assigned), slots) != (result["blocks"], result["episodes"], result["slots"]) or len(blocks) < 6:
        return {**result, "issues": ["minimum_or_structure_mismatch"]}

    first = min(block["window_start_unix_ms"] for block in blocks)
    last = max(block["window_end_unix_ms"] for block in blocks)
    issues = set()
    authority = pins["authority"]
    keys = authority["role_public_keys"]
    try:
        encoded_keys = {bytes.fromhex(value) for value in keys.values()}
    except (TypeError, ValueError):
        return {**result, "issues": ["fixture_authority_invalid"]}
    if (authority.get("scope") != "development_fixture" or not nonempty(authority.get("subject_namespace"))
            or keys.keys() != {"enrollment_steward", "scope_approver"} or len(encoded_keys) != 2
            or any(len(key) != 32 for key in encoded_keys)):
        return {**result, "issues": ["fixture_authority_invalid"]}
    enrolled = verified_statement(enrollment, "enrollment_steward", pins, first, issues)
    allowed = verified_statement(scope, "scope_approver", pins, first, issues)
    subjects = validate_enrollment(enrolled, assigned, issues) if enrolled is not None else set()
    if allowed is not None:
        validate_scope(allowed, plan, first, last, assigned, subjects, issues)
    return {**result, "admission": "withheld" if issues else "qualified_fixture", "issues": sorted(issues)}

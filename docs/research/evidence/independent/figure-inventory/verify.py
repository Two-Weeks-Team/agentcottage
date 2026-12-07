from collections import Counter
from functools import cache
from hashlib import sha256
import json
from pathlib import Path
import subprocess

from jsonschema import Draft202012Validator, FormatChecker


CUTOFF = "d2f07100e93802f9e98a1fece7937b743dd6e1bf"
DIRECTORY = "docs/research/evidence/independent"
SCHEMA = f"{DIRECTORY}/image-manifest.schema.json"
ALLOWED = set(Path(__file__).with_name("shareable-locators.txt").read_text().splitlines())


@cache
def git_blob(head, path):
    return subprocess.check_output(["git", "cat-file", "blob", f"{head}:{path}"], stderr=subprocess.PIPE)


@cache
def git_commit(head):
    return subprocess.check_output(["git", "cat-file", "-t", head], stderr=subprocess.PIPE) == b"commit\n"


def audit(path, validator):
    raw = git_blob(CUTOFF, path)
    manifest = json.loads(raw)
    issues = [f"schema {list(error.absolute_path)}: {error.validator}" for error in validator.iter_errors(manifest)]
    objects = set()
    verified_images = set()
    result = {"manifest": path, "sha256": sha256(raw).hexdigest(), "issues": issues}
    if issues:
        return result, objects, verified_images

    sources = {item["id"]: item for item in manifest["sources"]}
    commands = {item["id"]: item for item in manifest["commands"]}
    entries = manifest["entries"]
    if len(sources) != len(manifest["sources"]) or len(commands) != len(manifest["commands"]):
        issues.append("duplicate source or command ID")
    if len({entry["entry_id"] for entry in entries}) != len(entries):
        issues.append("duplicate entry ID")

    def check_refs(owner, refs, namespace):
        for ref in refs:
            if ref not in namespace:
                issues.append(f"{owner}: unresolved reference {ref}")

    repository_references = 0
    verified_references = 0
    for source in manifest["sources"]:
        if source["locator_type"] != "repository":
            continue
        repository_references += 1
        head, locator = source["head"], source["locator"]
        if locator not in ALLOWED:
            issues.append(f"{source['id']}: repository path outside the shareable inventory")
            continue
        try:
            if not git_commit(head) or sha256(git_blob(head, locator)).hexdigest() != source["sha256"]:
                issues.append(f"{source['id']}: exact commit or SHA-256 mismatch")
                continue
        except subprocess.CalledProcessError:
            issues.append(f"{source['id']}: exact Git object unavailable")
            continue
        objects.add((head, locator))
        verified_references += 1

    for key, command in commands.items():
        for field in ("environment_refs", "output_refs", "record_refs"):
            check_refs(key, command.get(field, ()), sources)

    for entry in entries:
        key = entry["entry_id"]
        try:
            if not git_commit(entry["exact_head"]):
                issues.append(f"{key}: exact head is not a commit")
        except subprocess.CalledProcessError:
            issues.append(f"{key}: exact head unavailable")
        for field in ("source_refs", "manifest_refs"):
            check_refs(key, entry.get(field, ()), sources)
        check_refs(key, entry.get("command_ids", ()), commands)
        verification = entry.get("verification", {})
        check_refs(key, verification.get("attestation_refs", ()), sources)
        native = entry.get("native_context", {})
        for field in ("receipt_refs", "observation_refs"):
            check_refs(key, native.get(field, ()), sources)
        asset = entry.get("asset")
        if asset:
            check_refs(key, (asset[field] for field in ("original_ref", "tool_ref", "shared_ref") if field in asset), sources)
            check_refs(key, (asset["command_id"],), commands)
            original = sources.get(asset["original_ref"], {})
            object_ref = (original.get("head"), original.get("locator"))
            if entry["status"] == "verified" and object_ref in objects:
                verified_images.add(original["sha256"])

    result.update(repository_references=repository_references, checked_repository_references=verified_references,
                  protected_references_unopened=len(manifest["sources"]) - repository_references,
                  entries=[{field: entry[field] for field in ("entry_id", "claim_id", "scope", "status")} for entry in entries])
    return result, objects, verified_images


schema = git_blob(CUTOFF, SCHEMA)
validator = Draft202012Validator(json.loads(schema), format_checker=FormatChecker())
paths = subprocess.check_output(["git", "ls-tree", "-r", "--name-only", CUTOFF, DIRECTORY], text=True).splitlines()
manifests = [path for path in paths if path.startswith(f"{DIRECTORY}/image-manifest.") and path.endswith(".json") and path != SCHEMA]
audits, objects, images = zip(*(audit(path, validator) for path in manifests), strict=True)
entries = [entry for result in audits for entry in result.get("entries", ())]
summary = {"scope": "metadata and exact-Git audit of existing schema-based figure manifests",
           "evidence_cutoff": CUTOFF, "schema_sha256": sha256(schema).hexdigest(), "manifests": audits,
           "nonempty_issue_manifests": sum(bool(result["issues"]) for result in audits),
           "distinct_checked_git_sources": len(set().union(*objects)), "distinct_verified_image_digests": len(set().union(*images)),
           "entry_scopes": dict(Counter(entry["scope"] for entry in entries)),
           "entry_statuses": dict(Counter(entry["status"] for entry in entries)),
           "protected_references_dereferenced": 0}
print(json.dumps(summary, indent=2, sort_keys=True))
raise SystemExit(bool(summary["nonempty_issue_manifests"]))

from hashlib import sha256
import json
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile


PINS = json.loads(Path(__file__).with_name("pins.json").read_bytes())


def git(*arguments):
    return subprocess.check_output(["git", *arguments])


def blob(head, path):
    return git("cat-file", "blob", f"{head}:{path}")


def compare_files(original, heads, paths):
    results = []
    for path in paths:
        expected = sha256(blob(original, path)).hexdigest()
        checked = {head: sha256(blob(head, path)).hexdigest() for head in heads}
        results.append({"path": path, "original_head": original, "sha256": expected, "checked_heads": checked,
                        "match": all(value == expected for value in checked.values())})
    return results


snapshot = Path(sys.argv[1]).read_bytes()
remote = {ref: value for value, ref in (line.split("\t") for line in snapshot.decode().splitlines())}
expected_refs = {"refs/heads/main": PINS["main"], PINS["methods_ref"]: PINS["methods_head"],
                 **{item["ref"]: item["tag"] for item in PINS["tags"]}}
refs = [{"ref": ref, "expected": digest, "observed": remote.get(ref), "match": digest == remote.get(ref)}
        for ref, digest in sorted(expected_refs.items())]

tags = []
study_key = blob(PINS["tags"][0]["commit"], PINS["allowed_signers_path"])
with tempfile.TemporaryDirectory(prefix="agentcottage-signers-") as directory:
    key = Path(directory) / "allowed-signers"
    key.write_bytes(study_key)
    for item in PINS["tags"]:
        tag = git("rev-parse", item["ref"] + "^{tag}").decode().strip()
        commit = git("rev-parse", item["ref"] + "^{commit}").decode().strip()
        digest = sha256(blob(commit, item["file"])).hexdigest()
        message = git("cat-file", "-p", tag)
        argv = ["git", "-c", "gpg.format=ssh", "-c", f"gpg.ssh.allowedSignersFile={key}", "verify-tag", tag]
        result = subprocess.run(argv, capture_output=True, text=True, timeout=6, check=False)
        print(shlex.join(argv), file=sys.stderr)
        print(result.stdout + result.stderr, end="", file=sys.stderr)
        print(f"exit {result.returncode}", file=sys.stderr)
        tags.append({"ref": item["ref"], "local_tag": tag, "peeled_commit": commit, "file": item["file"],
                     "file_sha256": digest, "signature_exit": result.returncode,
                     "match": (tag == item["tag"] and commit == item["commit"] and digest == item["sha256"]
                               and item["sha256"].encode() in message and result.returncode == 0)})

results = compare_files(PINS["original_results_head"], (PINS["author_head"], PINS["independent_head"]), PINS["result_paths"])
manuscript = compare_files(PINS["original_manuscript_head"], (PINS["author_head"],), PINS["manuscript_paths"])
summary = {"scope": "historical reference preservation and approved artifact byte identity",
           "remote_refs_snapshot_sha256": sha256(snapshot).hexdigest(), "refs": refs, "signed_tags": tags,
           "allowed_signers_sha256": sha256(study_key).hexdigest(), "sanitized_results": results, "manuscript_v1_0": manuscript,
           "protected_originals_accessed": 0, "new_experiment_authorizations_established": 0,
           "all_checks_matched": remote == expected_refs and all(row["match"] for row in refs + tags + results + manuscript)}
print(json.dumps(summary, indent=2, sort_keys=True))
raise SystemExit(not summary["all_checks_matched"])

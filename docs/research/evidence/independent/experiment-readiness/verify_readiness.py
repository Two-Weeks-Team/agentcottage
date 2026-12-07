from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys


repo = Path(sys.argv[1]).resolve()
kickoff = "1460755873575c1ef73734065f27cad6402078ad"
original = "8200e351445e6b3306101a17a97810b6093f6d6f"
corrected = "986a3661dbf7abd3c5bfa24c5a7a15b7e53d4714"
followup = "7c82ee4c313e171de304106349319daba9c795f8"
prior = "53869076d5574b736337c8114c9dd68e657d883b"
base = "docs/research/"
manifest = base + "2026-12-08-EXPERIMENT-READINESS-SHA256SUMS"
historical_development = {base + "r1/cases.json", base + "r1/oracle.json"}


def git(*arguments):
    return subprocess.check_output(["git", "-C", repo, *arguments])


def hash_blob(head, name):
    return sha256(git("show", f"{head}:{name}")).hexdigest()


def blob_id(head, name):
    return git("rev-parse", f"{head}:{name}").decode().strip()


def verify(head, parent=prior, authorized_files=13):
    git("merge-base", "--is-ancestor", kickoff, head)
    assert git("rev-parse", f"{head}^").decode().strip() == parent
    source = git("show", f"{head}:{manifest}")
    checked = {}
    withheld = {}
    for line in source.decode().splitlines():
        expected, file = line.split(maxsplit=1)
        if file in historical_development:
            token = blob_id(head, file)
            assert token == blob_id(kickoff, file)
            withheld[file] = token
        else:
            assert hash_blob(head, file) == expected, file
            checked[file] = expected
    assert len(checked) == authorized_files and set(withheld) == historical_development
    return {"manifest_sha256": sha256(source).hexdigest(), "checked_sha256": checked,
            "development_case_and_oracle_checked_only_by_git_blob_id": withheld}


historical = (base + "PROTOCOL.md", base + "RESULTS.md", base + "PREREGISTRATION-V2.md",
              base + "PREREGISTRATION-V2.1.md", base + "R2-FIRST-RESULT.md",
              base + "2026-12-07-R21-FIRST-RESULT.md", base + "r1", "output/pdf")

if sys.argv[2:] == ["--followup"]:
    audited = verify(followup, parent=corrected, authorized_files=15)
    git("diff", "--exit-code", corrected, followup, "--", *historical)
    changed = git("diff", "--name-only", corrected, followup).decode().splitlines()
    assert set(changed) == {manifest, base + "2026-12-08-EXPERIMENT-READINESS.md"}
    readiness = git("show", f"{followup}:{base}2026-12-08-EXPERIMENT-READINESS.md").decode()
    anchor = git("show", f"{followup}:{base}M2-RUN-ANCHOR.md").decode()
    implementation = git("show", f"{followup}:{base}m2-rehearsal/src/anchor.rs").decode()
    assert "Enrollment of the pilot route and its actors is pending." in readiness
    assert "36 distinct direct URL entries" in readiness
    assert "at most 60 minutes apart" in readiness and "at most 3,600 seconds" in anchor
    assert 'anchor.host_binding != "5aa91194-1ef1-484d-9cee-f493ee09cfa3"' in implementation
    assert 'anchor.worktree_id != "identity:wt2:local:b4adfc4f-bf78-4580-9011-354d55b2b8e0"' in implementation
    assert "anchor.grant_epoch == 0" in implementation
    assert "anchor.expires_at.saturating_sub(anchor.valid_from) > 3_600" in implementation
    assert "collect::<BTreeSet<_>>().len() != ROLES.len()" in implementation
    print(json.dumps({"head": followup, "parent": corrected, **audited, "changed_files": changed,
                      "m2_wiring_and_roles_pending": True, "real_endpoints_admitted": False}, indent=2, sort_keys=True))
    sys.exit()

initial = verify(original)
final = verify(corrected)
git("diff", "--exit-code", prior, corrected, "--", *historical)
changed = git("diff", "--name-only", original, corrected).decode().splitlines()
assert set(changed) == {manifest, base + "2026-12-08-EXPERIMENT-READINESS.md"}
document = git("show", f"{corrected}:{base}2026-12-08-EXPERIMENT-READINESS.md").decode()
assert "Distinct authenticated owner, executor, independent observer and successor" in document
assert "The 99 primary profiles remain open." in document
assert "No real episodes" in document

print(json.dumps({
    "scope": "project-internal exact readiness record audit",
    "original": {"head": original, **initial},
    "corrected": {"head": corrected, **final},
    "historical_files_unchanged_since_parent": list(historical),
    "correction_files": changed,
    "external_review_verified": False,
    "new_empirical_endpoints_admitted": False,
}, indent=2, sort_keys=True))

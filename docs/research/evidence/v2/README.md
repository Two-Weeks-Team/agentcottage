# Evidence register · validation v2

## Protocol freeze

GitHub created [PR #2](https://github.com/Two-Weeks-Team/agentcottage/pull/2) at 2026-12-07 09:08:40 UTC on exact head `2c2971a5a9a429d025e0e5b3f1dbb211ff2cbb34`. The signed tag `research/prereg-v2.0` was pushed atomically with that branch. The tag object is `f466027534bb62eeac4b152a44e7ce3d8210e8f0`. GitHub's authenticated tag-object API returned HTTP 200 at 09:08:42 UTC. The signed protocol file SHA-256 is `b33dd868a998b0ad95caf7b0dcaadb4232a9de0e00690296618e6eaac904d9b6`. Use the [study public key](allowed-signers) to verify the signed object locally. The GitHub receipt supplies server time and the detached study key verifies study bytes.

```sh
git ls-remote origin refs/tags/research/prereg-v2.0 'refs/tags/research/prereg-v2.0^{}'
git -c gpg.format=ssh -c gpg.ssh.allowedSignersFile=docs/research/evidence/v2/allowed-signers verify-tag research/prereg-v2.0
gh pr view 2 --repo Two-Weeks-Team/agentcottage --json createdAt,headRefOid,url
gh api -i repos/Two-Weeks-Team/agentcottage/git/tags/f466027534bb62eeac4b152a44e7ce3d8210e8f0
```

## R2 development

`r2-development.log` records locked format, strict Clippy, tests and release build, two deterministic development runs, one intentional failed-gate score, and one intentional invalid-cohort score. The trace and score files are development evidence.

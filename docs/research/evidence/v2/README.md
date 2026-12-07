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

## R2 candidate freeze

GitHub created [PR #3](https://github.com/Two-Weeks-Team/agentcottage/pull/3) at 2026-12-07 09:16:41 UTC on exact head `73481db4a349425e095f1e1e8ff09e83b06e21ee`. Signed tag `research/r2-candidate-v0.2.0` resolves to object `66a87cb7b6981aa3db5b86def52eb87687028906`. The remote tag-object API recorded HTTP 200 at 09:16:43 UTC. The signed source and development artifact manifest `R2-SHA256SUMS` has SHA-256 `cf9985469df3cc9104f8210cc3baffa372180292cbbec1eb465779d360089114`. The release binary hash is `a96f95cfb56acb79adaa02277dd00ab6e5cde767529817834616dffe2b9bf20c`. The candidate, simulator and scorer share this binary and executable freeze. GitHub reported CodeRabbit skipped on both PRs. Independent review and sealed scoring were requested via Orca handoff `msg_cacfdb9905f2`. No sealed data was accessed when preparing these records.

The coordinator independently verified both SSH signatures against the pinned study key and matched both manifest digests. GitHub reports the key as unknown. Verification relies on the pinned study key for the tag signature and the GitHub server's responses for timestamps. Independent first-score custody and review run under `ctx_89e60da9cf98`.

The two v2 tag API response times above were transcribed at execution. Their raw response bytes and headers were not retained. The PR creation times, independently observed remote tag refs and signature checks remain independently inspectable. The later v2.1 receipts have retained raw responses and full-response digests. [V2.1 evidence register](../v21/README.md)

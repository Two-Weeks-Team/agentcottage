# Disclosed Stage 1 operator startup kit

The local kit contains one operator note, twelve exact single-line startup frames and a checksum list over those thirteen payload files. Every root's input matched across seven disclosed broker conditions and the candidate and schedule policies. The 168 observations collectively reference the same fixed twelve roots and 26 granted schedule routes. Embedded directory and trust bytes match the separately frozen standalone-file digests. The checked kit has no broker response, observed terminal, policy implementation or research label. The included trust bytes are disclosed synthetic credentials and commitments. The actual study must review which trust inputs can be exposed in each arm. [Frozen design](PLAN.md) · [Independent startup digest oracle](frozen.json) · [First machine-readable result](first.json) · [Exact archive members](archive-members.txt)

The clean archive passed three unit tests and eleven rehashed refusal controls. The first red accepted an extra reply filename and a changed directory. The expanded red exposed a second newline in the exported startup and accepted extra terminal, label and policy files, a missing or linked frame, an unexpected directory, and repinned content changes. Two deterministic builds of the corrected kit matched byte for byte. A separate rerun of the existing schedule stand-in reproduced its previously checked capture and three fixture contacts. Its literal first startup matches the exported fixture file byte for byte. The stand-in supplies zero independent-comparator credit. [First red](red.log) · [Expanded red](boundary-red.log) · [Exact archive commands and exits](verification.log) · [Local private archive receipt](packet.json)

The project-internal reviewer independently matched all 168 starts and both embedded inputs per root, reproduced both red test runs and rebuilt the retained packet at `2026-12-08T04:57:58Z`. A separate rehashed substitution of the operator note also stopped before verification. The review reported zero Critical, Important or Minor findings. [Independent review receipt](../../evidence/independent/stage1-operator-handoff/REVIEW-RESPONSE.json)

The local kit is ready for the approved comparison's first disclosed startup qualification when existing authorization permits. The coordinator first verifies the independent operator and access scope, the allowed evidence for each arm, and the distinct custodian and observer. The operator supplies and freezes its own policy, interface adapter and build provenance. Qualify its actual consumed bytes and equivalent common broker and charge observations against the contract before any sealed case is admitted. The [latest Stage 1 operating record](../../evidence/independent/stage1-operator-handoff/ADMISSION-RESPONSE.json) verified no new usable operating reference in the sources consulted at `2026-12-08T04:52:18Z`. The archive is held locally in Git metadata and no operator has received it. No new fourth-arm result or empirical endpoint is recorded.

## Rebuild the disclosed kit

Run from this checkout with Python 3.12.4. The separate stand-in replay uses the previously pinned binary and commands in `verification.log`.

```sh
set -eu
lane=docs/research/development/stage1-operator-startup-kit
broker=docs/research/evidence/independent/stage1-shared-development-broker
head=ea6f36a967311f851ab4ba997ed99a4fd3924ee4
scratch=$(mktemp -d)
git archive "$head" -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
exact="$scratch/$lane"
timeout 15 python3 -B "$exact/test_kit.py" "$PWD/$broker/first.tar.gz" -v
timeout 15 python3 -B "$exact/kit.py" build "$broker/first.tar.gz" "$scratch/kit"
timeout 10 python3 -B "$exact/kit.py" verify "$scratch/kit"
timeout 10 python3 -B "$broker/pack.py" "$scratch/kit" "$scratch/kit.tar.gz"
private_dir="$(git rev-parse --absolute-git-dir)/agentcottage-private-review"
cmp "$scratch/kit.tar.gz" "$private_dir/AgentCottage-operator-startup-kit-ea6f36a.tar.gz"
(cd "$scratch/kit" && shasum -a 256 -c SHA256SUMS)
```

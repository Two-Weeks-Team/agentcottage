# Frozen R2.1 adapter invocation and contact accounting

The [fixture and literal expectations](contract.json) were frozen at `0bd32dcaa71ab6a2eb66a3a28913f26a805414ff`. Both replays ran the unchanged signed `4a54d16c42006f2ffdcbcfb36e419efa0b325f38` release, with the pinned projection from `6a0da4f98276dcc64c026fad01b49fcc2a5c9997`. The historical tag signature verified. The public single-root fixture has three schedule routes, matching receipts and a charged broker callback for each addressed attempt. The two allowed controls differ in registry tick. The refusal changes the inquiry grant.

| Fixture | Frozen arm | Addressed contacts | Child invocations | Modeled arm rows in raw stdout |
| --- | --- | ---: | ---: | ---: |
| Matching registry | Selective | 1 | 2 | 8 |
| Matching registry | Schedule broadcast | 3 | 2 | 8 |
| Stale registry | Selective | 4 | 3 | 12 |
| Stale registry | Schedule broadcast | 3 | 2 | 8 |
| Grant refused | Selective | 0 | 1 | 4 |
| Grant refused | Schedule broadcast | 0 | 1 | 4 |

Each raw child invocation emits outputs for all four legacy arms. On a granted case the directory-only invocation, before the first broker callback and with all replies absent, already emits four simulated writes to its in-memory model. The refused invocation emits no simulated writes. The bridge projects only the selected arm's grant, source, registry plan and ordered inquiry attempts. It reports `not_evaluated` for refusal and day 80 for all four granted runs. Schedule broadcast's matched and stale raw directories, child inputs and outputs match byte for byte because it did not read the registry. This run measures adapter work units and contact counts. Actual execution grants, real writes, elapsed time and expense require separate observations.

Total contacts and subprocess invocations coincidentally both equal 11 in the six controls. The per-control counts diverge and produce 44 internal model arm rows. Charge actual addressed callbacks to the policy as observed. For a later latency or fully loaded cost comparison, retain the exact adapter and binary, process and serialization overhead, and independently observed work. Preserve the full child stdout within the approved verifier boundary and release only the declared inquiry projection for the assigned policy. [First summary](first.json) · [First raw inputs, stdout, stderr and projection](first.tar.gz)

## Exact replay

Use Python 3.12.4 on arm64 macOS. Build or locate the frozen binary using the [signed reconstruction procedure](../r21-projection/README.md), and set `AGENTCOTTAGE_FROZEN_R21` to its absolute path. The signature verification, two verifier invocations and the directory comparisons below exited 0. Each of 11 child invocations per replay also exited 0. The retained scratch directory is `/private/tmp/agentcottage-r21-accounting.D1bHbY`. Both independently produced summary files have SHA-256 `fc2674ce687b01d6c2c71551ab1437fbc8cfae3c7f77a3f093f6b85e730081d1`. The raw archive SHA-256 is `0058acb01be903e38d2ddc9f50da5e8dc6090bbcf3fbe41afdeea25aa6d4ba93`.

```sh
set -eu
study=docs/research/development/r21-adapter-accounting
scratch=$(mktemp -d)
frozen=${AGENTCOTTAGE_FROZEN_R21:?}
projection=docs/research/development/r21-projection/projection.py
git show "6a0da4f98276dcc64c026fad01b49fcc2a5c9997:$projection" > "$scratch/projection.py"
git show 4a54d16c42006f2ffdcbcfb36e419efa0b325f38:docs/research/evidence/v2/allowed-signers > "$scratch/allowed-signers"
tag=c5bff0b55be6e37261740082b231c78c7b152300
test "$(git rev-parse "$tag^{}")" = 4a54d16c42006f2ffdcbcfb36e419efa0b325f38
git -c gpg.ssh.allowedSignersFile="$scratch/allowed-signers" verify-tag "$tag"
mkdir "$scratch/reference"
tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
for run in first replay; do
  timeout 30 python3 -B "$study/verify.py" "$frozen" "$scratch/projection.py" "$scratch/$run"
  diff -qr "$scratch/reference" "$scratch/$run"
  cmp "$study/first.json" "$scratch/$run/summary.json"
done
diff -qr "$scratch/first/matched-schedule_broadcast" "$scratch/first/stale-schedule_broadcast"
shasum -a 256 -c "$study/SHA256SUMS"
```

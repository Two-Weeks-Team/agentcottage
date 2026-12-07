# Frozen R2.1 compatibility with a common broker

This development run exercised the unchanged frozen release on public fixtures. It matched all **12** archived inquiry projections (three roots, four legacy arms) on grant, source, registry lookup and ordered route plan. Repeating each visible case with a neutral stratum also matched. The bridge retains broker calls and releases replies in policy phases. It gives an actionable Stage 1 compatibility proposal. Actual transport authentication, field time and cost, independent comparator operation and the sealed gates require separate evidence. [Frozen procedure](PLAN.md) · [Independent oracle](oracle.json) · [First profile](evidence/profile.json)

| Starting condition | R2.1 projection result |
| --- | --- |
| Structurally matching direct coverage | One registry contact, no schedule contact, day 72. The broker held day 73 on the skipped route. This retains the false-closure counterexample for a structurally accepted but inaccurate proof. |
| Malformed uncontacted receipt under that coverage | Same projected inputs, digests, contact sequence and day 72. Direct eager invocation with the malformed receipt in the file exited 2. |
| Malformed contacted receipt after empty registry reply | Registry and one schedule dispatch recorded. The final invocation exited 2 with no terminal inquiry. |
| Expired proof or registry timeout | Registry and one schedule dispatch, day 73. The recorded registry outcomes differ. |
| Explicit empty or timed-out governing route | Registry and one schedule dispatch, day 72 in both cases. Their broker outcomes remain distinct. |
| Denied action | No dispatch, `not_evaluated`. |

In the eager CLI, `main.rs` lines 12–19 and 29–38 deserialize the complete file and `model.rs` lines 293–304 validate even uncontacted receipt bodies. The bridge uses the pinned binary with a fresh projected input at each phase. `run.rs` lines 26–41 and 78–114 let a registry reply determine the route plan. Schedule receipt bodies are released only after the planned dispatch and used in the last invocation. The bridge runs at most three frozen subprocesses per arm and root. Each receives only the public directory and data already delivered to this arm. Legacy simulated effects and observer faults are confined to the model. The comparison still needs an independently verified process boundary and one common actual H2 executor and observer adapter.

The two legacy inputs for explicit empty versus unavailable are identical. The transport transcript preserves the difference. This agrees with the frozen standalone semantics. A modern arm may explicitly abstain on governing-response loss. The proposed primary H1 cross loses proof attachments while holding ordinary replies complete. A later ordinary-silence stress comparison needs a fixed methods ruling on divergent semantics. Report adapters' process and serialization time separately from addressed contacts before claiming latency or full cost parity. The current materialized route phase validates the complete set of planned replies together, so a malformed early reply can lead to a different failure point than the live sequential transport. The only malformed contacted control here has one schedule endpoint.

## Exact provenance and replay

- Frozen source `4a54d16c42006f2ffdcbcfb36e419efa0b325f38`, annotated object `c5bff0b55be6e37261740082b231c78c7b152300`. Signature verified with the historical allowed signers, manifest hash `670107111cd3e19f44efbff79aff81f7538d96cd836aa692fc37ddac9f73a54d`. All 17 source and evidence entries verified. The signature uses the project's historical signer.
- A first release build without the recorded remapping flag produced `8a3dc6158ee5bcc28cce4bb6941077f7cfbc405f3f323b7fcdf08d2474f0b9d2`. The flag in the frozen build log reproduced the signed `9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83` and matched the existing local release file byte for byte. The unmodified CLI replayed the full historical public trace byte for byte (`7b2bb50410b7db16d05c3404124330919a91e9fef6c7701c015b19fe94a5c582`). Its eight locked tests passed.
- The prospective development freeze is `ecf36dd` and the exercised bridge is `a23975de4a390e9b781bb8295d0c95388ff06dd1`. One red test failed as expected against the empty scaffold and four green tests passed in the exact bridge archive. The first projected trace and repeat were byte-identical with uncompressed SHA-256 `b538ca1c77bd29d8a898900ae314ee1e5318569cf51393fe5188dffac0ea0914`. The trace retains per-phase receipts and planned and issued calls for synthetic controls only. [Red](evidence/red.log) · [Green](evidence/green.log) · [Full first trace](evidence/first.json.gz)

Run on arm64 macOS with Rust/Cargo 1.95.0 and Python 3.12.4. Raw local build logs are retained in `/private/tmp/agentcottage-r21-projection.u5zqee`.

```sh
set -eu
set -o pipefail
root=$PWD
scratch=$(mktemp -d)
mkdir "$scratch/frozen" "$scratch/bridge"
tag=c5bff0b55be6e37261740082b231c78c7b152300
frozen=4a54d16c42006f2ffdcbcfb36e419efa0b325f38
study=docs/research/development/r21-projection
git archive "$frozen" -- docs/research/r2 docs/research/PREREGISTRATION-V2.1.md \
  docs/research/evidence/v21 docs/research/evidence/v2/allowed-signers | tar -xf - -C "$scratch/frozen"
git archive a23975de4a390e9b781bb8295d0c95388ff06dd1 -- "$study" | tar -xf - -C "$scratch/bridge"
test "$(git rev-parse "$tag^{}")" = "$frozen"
git -c gpg.ssh.allowedSignersFile="$scratch/frozen/docs/research/evidence/v2/allowed-signers" verify-tag "$tag"
cd "$scratch/frozen"
shasum -a 256 -c docs/research/evidence/v21/R21-SHA256SUMS
timeout 60 cargo test --manifest-path docs/research/r2/Cargo.toml --locked --offline
RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" \
  timeout 60 cargo build --manifest-path docs/research/r2/Cargo.toml --locked --offline --release
binary=docs/research/r2/target/release/agentcottage-research
test "$(shasum -a 256 "$binary" | cut -d ' ' -f 1)" = 9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83
timeout 30 "$binary" run docs/research/r2/development/cases.json > "$scratch/legacy.json"
cmp "$scratch/legacy.json" docs/research/evidence/v21/r21-development-traces.json
cd "$scratch/bridge/$study"
shasum -a 256 -c SHA256SUMS
AGENTCOTTAGE_R21_ARCHIVE="$scratch/frozen" timeout 30 python3 -B -m unittest -v
timeout 30 python3 -B replay.py "$scratch/frozen" > "$scratch/first.json"
timeout 30 python3 -B replay.py "$scratch/frozen" > "$scratch/repeat.json"
gzip -dc "$root/$study/evidence/first.json.gz" > "$scratch/recorded.json"
cmp "$scratch/first.json" "$scratch/repeat.json"
cmp "$scratch/first.json" "$scratch/recorded.json"
```

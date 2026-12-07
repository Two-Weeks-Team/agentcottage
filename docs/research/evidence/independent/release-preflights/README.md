# Independent M2 and Stage 1 release preflight review

Project-internal verification under the [plan](PLAN.md) pinned at `5e296f7d7d09065aef801c606cf5d61349c6c448`. The complete recipe results and derived values are in the [M2 transcript](m2.log), [Stage 1 transcript](stage1.log) and [machine-readable summary](first.json).

## M2

Both seven-entry manifests verified at exact `70f653d83b5568aed0700aa311bacf484af7ca79` and README-scope follow-up `2901a64f8ebedb90d040389333aff178c1e21399`. Their SHA-256 digests are `2f6127b2a8e005c4ce319f036462b78fbf393c3972537e4c26d167669bbe7d30` and `a85889acbbc5e11b616bb6590f0697bdc1814975575945981123f33c77324971`. The release source is `5a2a4e7c2dd55adeadb7509e448021c6923f308b`, tree `975d9ef55dc647cd0c7bf64f50822042c748c1c5`. Two clean builds reproduced both binaries byte for byte, including after 22 passing release tests. Both `codesign --verify --strict` checks exited 0. Unadorned startup exited 2 with usage text and empty stdout. The embedded signatures are linker-generated ad hoc signatures. The Mach-O metadata identifies arm64, minimum macOS 11.0, SDK 27.2, linker 27106.1 and two system libraries.

| Binary | Bytes | SHA-256 |
| --- | ---: | --- |
| `m2-wire` | 2,839,200 | `be61ca8ba416969bc9207fb6480415aaaef6a9c09d0e725ce772008955e8a688` |
| `m2-verify-anchor` | 707,520 | `6f34fa5c20124c4cc7d6ea20ad25b3240db7b227ba1d1353437965c0f49c5f61` |

The kickoff commit's exact `README.md` recomputed to `5d960fe610b32ecfccd03304b97b6b7c178c3d7abb7db968a1d321d77f82f824`. The author's unchanged sanitized paired output records the same digest and no status entries for that path on the reported Mac mini. Full checkout cleanliness, exact enrolled actor and journal authority, package receipt and startup on that receiver, clocks and the offline route's terminal state still require separate evidence. No new paired action was taken in this review. The local reproducibility and README check support pilot preparation. Actual effect, independent read-back and returned successor receipt remain open. [Prior request-path verification](../m2-request-path-gate/README.md)

The first local wrapper exited 1 because `status` is reserved in zsh. The retained Bash recipe and all verification steps exited 0. [First wrapper output](m2-first-command.log)

## Stage 1

All eight supplied manifest entries verified at exact preflight head `a08fc946dff66aceabdffd59270166345110579a`. The manifest SHA-256 is `e265e57046a54504b65c3f9bc0fd01e4a922db2064ba8e7119ffe233d4782323`. The candidate source `53b760f3e5d7f51d81c54115fe381cb285f4baa3`, tree `57bd49ca8b31cee00f67a0054cf00c3916925ce8`, rebuilt byte-identically in two clean exports and passed all 80 release-mode tests. The historical R2.1 rebuild matched the digest covered by its verified signed tag. Both binaries also passed local strict integrity checks for their ad hoc embedded signatures.

| Binary | Bytes | SHA-256 |
| --- | ---: | --- |
| `r2-stage1` | 3,886,752 | `ec48101cb784193892f0f1a3248f49629d595b0eddeb23d122a8e4783b00d86b` |
| `r21-frozen` | 844,080 | `9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83` |

Three disclosed replay families match their archived bytes. The comparator-declaration replay retained 98 attempts, 48 H2 assignments, 14 observed proof-free starts and 12 synthetic comparator attestations. All 99 primary H1 profiles stay inconclusive. The separately reviewed later baseline launch reconstruction retains its own disposition. The H1 loss replay reproduced 33 passing of 48 crossed profiles and both adverse controls at 19 and 26 contacts. Both H2 fixtures retain 192 assigned rows each, with exact canonical, unresolved and separately proven unauthorized dispositions. The reproducible executable pins qualify the candidate-owned and historical binaries. An independently operated comparator, verified equivalent access and cost capture, a completed prospective freeze and fresh sealed assignments remain open. [Frozen baseline replay](../stage1-frozen-baseline-startup/README.md) · [Development H1 figure and evidence](../h1-inline-relay/README.md)

## Reproduce

Use local arm64 macOS, Rust/Cargo 1.95.0, macOS SDK 27.2, Python 3.12.4 and cryptography 48.0.0. The M2 verification and original Stage 1 recipe ran in private scratch exports. The Stage 1 invocation directs Git reads to the existing objects and gives the authored script a separate worktree path. No ref is changed.

```sh
set -eu
review=docs/research/evidence/independent/release-preflights
author=$(cd ../hypothesis-validation && pwd -P)
m2=$(mktemp -d)
bash "$review/replay_m2.sh" "$author" "$m2"
head=a08fc946dff66aceabdffd59270166345110579a
stage1=$(mktemp -d)
mkdir "$stage1/worktree" "$stage1/buildroot"
git -C "$author" archive "$head" -- docs/research/{GOAL.md,2026-12-08-METHODS-ANCHOR-REGISTRATION.md,r2/Cargo.toml,r2/Cargo.lock,development/stage1-binary-preflight} > "$stage1/exact.tar"
tar -xf "$stage1/exact.tar" -C "$stage1/worktree"
common=$(git -C "$author" rev-parse --path-format=absolute --git-common-dir)
(
  cd "$stage1/worktree"
  GIT_DIR="$common" GIT_WORK_TREE="$stage1/worktree" TMPDIR="$stage1/buildroot" \
    timeout 250 sh -x docs/research/development/stage1-binary-preflight/reproduce.sh
)
```

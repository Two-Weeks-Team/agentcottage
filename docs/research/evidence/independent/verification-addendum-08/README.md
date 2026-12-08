# Working addendum 08 private review packet

The [working addendum](../../../manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-08.md) consolidates the disclosed H1 preparation, physical allocation, signed observer join, first checkpoint and current-history read controls. Technical evidence is fixed at ac31314e595311cab93bb9b76f6fd7ff4aea5f7c. The packet build head is 84d9c5d0e28d71470385d4b360a2f57afe471ab5. Earlier manuscripts, scored results and the methods-only registration retain their original versions. [Packet receipt](packet-receipt.json) · [Historical and prospective dispositions](../verification-addendum-05/verdicts.json)

The local archive contains 214 exact Git files, including four historical source versions at their own Git paths. It verifies 88 figure-source references to 86 exact Git versions, nine historical object pins, 22 direct manuscript links and 218 outer checksums. The retained addendum 07 has 157 separately verified checksums. Two builds match byte for byte. The offline fixture replay passes fifteen test methods, replays all five reported figures and compares the supporting JSON and receipt files byte for byte. A one-byte edit to a versioned checksum source in a disposable extraction fails verification. The first link-parser error and a rejected figure-scope mismatch are retained. The corrected selection uses the original manifest's conditional arithmetic scope for the charge partition. [Exact replay and build](build.log) · [Recorded tamper control](tamper.log) · [Initial build failure](initial-build-failure.log) · [Scope check failure](scope-check-failure.log)

The archive remains local under this worktree's Git metadata with mode 0600. It adds zero empirical endpoints and includes zero protected originals. The external review gate and the four-arm, representative field, paired native and real H3 studies remain open. [Operating scope and references](../h1-current-history-read-review/OPERATING-REFERENCE-RECHECK.json)

## Rebuild and replay

Use the previously retained addendum 07 archive, Python 3.12.4, jsonschema 4.26.0, cryptography 48.0.0 and Matplotlib 3.10.8 with DejaVu Sans. Set FIGURE_PYTHON to the interpreter with the locked figure dependencies if they are installed separately.

```sh
set -eu
umask 077
lane=docs/research/evidence/independent/verification-addendum-08
packer=docs/research/evidence/independent/stage1-shared-development-broker/pack.py
head=84d9c5d0e28d71470385d4b360a2f57afe471ab5
private_dir="$(git rev-parse --absolute-git-dir)/agentcottage-private-review"
scratch=$(mktemp -d)
timeout 45 python3 -B "$lane/prepare.py" "$PWD" "$head" \
  "$private_dir/AgentCottage-private-review-addendum-07-70d84da.tar.gz" "$scratch/stage"
timeout 45 python3 -B "$packer" "$scratch/stage" "$scratch/packet.tar.gz"
cmp "$scratch/packet.tar.gz" "$private_dir/AgentCottage-private-review-addendum-08-84d9c5d.tar.gz"
mkdir "$scratch/packet"
tar -xzf "$scratch/packet.tar.gz" -C "$scratch/packet"
(cd "$scratch/packet" && shasum -a 256 -c SHA256SUMS)
timeout 60 sh "$scratch/packet/supplement/$lane/replay.sh" "$scratch/packet" "$scratch/replay"
```

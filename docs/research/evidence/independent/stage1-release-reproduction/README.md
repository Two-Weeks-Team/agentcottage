# Stage 1 byte-identical local release reconstruction

The composed Rust command at `c5b7638544402635987d62ac5066be60c6259103` and disclosed evidence at `241c8216f6231102e243894a09648a1e51c01117` share the same Rust source and replay script. All 24 supplied evidence checksums verified. Two clean locked offline release builds used different source and target paths on the same arm64 macOS host. Both produced a 3,382,864-byte Mach-O with SHA-256 `bd9f4e486f57db5278c87c45e20adf4a4b467cc9c736c469df5ac7586a803ebd`, UUID `6B18440D-EF3B-3F2E-B0FB-AE6743B07EAF`, and valid strict local signature verification. The build advertises macOS 11.0 as its deployment minimum. [Plan](PLAN.md) · [Machine-readable pins and file digests](first.json)

The release suite passed all 79 tests. Each binary reproduced all 427 files in the disclosed public composed archive byte for byte. The stale and counterfactual safety reports, the passing single fixture cell and four integrity refusals stayed in their original scopes. The repeated summary SHA-256 is `f7edda166c8b379368b28148622f7509bf72445fc7e5fa8eebaee1733f73efb2`. [Locked commands, counts and exits](verification.log) · [Composed fixture review](../../../development/stage1-admission-qualification/README.md)

The signed local R2.1 tag object `c5bff0b55be6e37261740082b231c78c7b152300` verifies against the historical project key and resolves to `4a54d16c42006f2ffdcbcfb36e419efa0b325f38`. The frozen comparator rebuilt to its signed SHA-256 `9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83`. Its disclosed legacy traces and separate adapter/accounting replay matched the respective first archives byte for byte. The adapter replay used pinned projection `6a0da4f98276dcc64c026fad01b49fcc2a5c9997`. [Adapter verification](adapter.log)

The earlier unequal unremapped debug binaries each contain their own extraction prefix 224 times. The current reproduction uses the documented release optimization and source-prefix remapping on the composed head. The earlier debug checks used a different code head as well as different build settings. The initial reconstruction preparation hit a missing parent directory. A later first attempt built and replayed the release binaries, then its test compile failed because the selective archive omitted two public `include_str!` fixtures. Adding the parent and exact declared test fixtures to the extraction resolved those two setup failures. Both first failure logs and the successful rebuild are retained. [Debug prefix probe](debug-prefix.log) · [Preparation refusal](preparation-first-refusal.log) · [Initial release test extraction](release-fixture-extraction-first.log)

This package qualifies local binary reconstruction and public fixture replay on the recorded toolchain. The independent operating roles, authenticated empirical capture, complete prospective freeze, fresh holdouts and actual M2/H3 gates remain open.

## Reproduce

From the independent-validation root, pass the local checkout holding the composed code and the current checkout holding the signed R2.1 object. Use a new scratch path.

```sh
d=docs/research/evidence/independent/stage1-release-reproduction
scratch=$(mktemp -d)
bash "$d/reproduce.sh" /absolute/path/to/hypothesis-validation "$PWD" "$scratch/run"
python3 -B "$d/summarize.py" "$scratch/run" > "$scratch/summary.json"
cmp "$d/first.json" "$scratch/summary.json"
```

The commands use Rust and Cargo 1.95.0, Xcode and macOS SDK 27.2, and `ld-27106.1`. Every build and fixture CLI invocation is bounded by a timeout. [Evidence SHA-256 manifest](SHA256SUMS)

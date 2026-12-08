# H2 same-record confirmation diagnostic

The locked scorer from `53b760f3e5d7f51d81c54115fe381cb285f4baa3` reproduced all four disclosed controls' original stdout bytes and exits. Every run preserves 192 assigned records. The secondary diagnostic evaluates independent confirmation and the raw executor claim against the same reference in each of the two records for all 32 roots. A separate matched-input check labels a root when the rule contrast can hold claim, runtime input, effect and authority state fixed. Each mismatch retains both same-record results and its place in the 32-root denominator. [Plan](PLAN.md) · [Source and binary pins](pins.json) · [Literal oracle](oracle.json) · [Exact original scorer calls](evidence/commands.json)

| Signed synthetic control | Original confirmation gate | Matched roots | Reason to withhold full rule isolation | Ordinary-0 exact errors, independent / raw executor |
| --- | --- | ---: | --- | --- |
| Asymmetric claims | Pass | 31/32 | Raw claims differ | Schedule 0/0, executor arm 0/1 |
| Shared wrong claim | Pass | 32/32 | — | Both records 0/1 |
| Shared correct claim | Fail | 32/32 | — | Both records 0/0 |
| Shared wrong claim, executor runtime missing | Pass | 31/32 | Runtime inputs differ | Schedule 0/1, executor arm 1/1 |

In the matched shared-wrong control each record has one missed and unsupported raw executor confirmation, with zero errors for independent confirmation. On the schedule record, the original filtered executor projection suppresses the unsupported positive. In the missing-runtime control the executor-arm record produces one exact error under each rule. Independent confirmation misses an expected result, while the raw executor rule both misses it and asserts an unsupported positive. The scope of the original signed comparison and its preserved disposition stay in the source packet. This diagnostic separates an end-to-end comparison between arms from a rules comparison on the same record. [Machine summary](evidence/summary.json) · [Full 32-root results for all controls](evidence/first.json.gz) · [Original signed fixture replay](../../evidence/independent/h2-confirmation-input-parity/README.md)

Three unit tests cover four separately constructed field conditions. Matching missing runtime inputs retain both expected misses. A missing runtime record differs from an explicit empty read and a foreign-scope read. A proven unauthorized start stays visible when its effect audit is unresolved, while the same-record effect grade is withheld. Source, attribution and grant decisions remain separate. These are development checks on disclosed inputs. The prospective comparison, actual authenticated effect and authority evidence, untouched custody and external review retain their existing gates.

## Reproduce

The plan and oracle were frozen at `d2d2ee8048f591327504d8036833cec1ec2d813e`. The first failing test at `6ccd4bd` exited 1 because the diagnostic module did not exist. The clean export at `80dadfd5e329c717bb3f7ff86031af4917eedba3` passed all three tests and reproduced the first 32-root results and all four raw scorer streams byte for byte. Use Python 3.12.4 and the pinned executable from the [locked release preflight](../../evidence/independent/release-preflights/README.md#stage-1). The four child exits are 0, 0, 1 and 0. The wrapper exits 0 after verifying those values and the original stdout and stderr. [Red](evidence/red.log) · [Green](evidence/green.log) · [Archive replay and refactor check](evidence/archive.log) · [Checksums](SHA256SUMS)

```sh
set -eu
lane=docs/research/development/h2-same-record-confirmation
repo="$PWD"
binary=/path/to/r2-stage1
scratch=$(mktemp -d)
git archive 80dadfd5e329c717bb3f7ff86031af4917eedba3 -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
exact="$scratch/$lane"
archive=$(jq -r '.archive_head + ":" + .archive_locator' "$exact/pins.json")
git show "$archive" > "$scratch/parity.tar.gz"
timeout 20 python3 -B "$exact/test_confirmation.py" -v
timeout 55 python3 -B "$exact/replay.py" "$repo" "$scratch/parity.tar.gz" "$binary" "$scratch/first" > "$scratch/replay.json"
gzip -dc "$exact/evidence/first.json.gz" > "$scratch/expected.json"
cmp "$scratch/expected.json" "$scratch/replay.json"
(cd "$lane" && shasum -a 256 -c SHA256SUMS)
```

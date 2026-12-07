# Independently pinned nonce checkpoint development result

The read-only checkpoint contract, fixed source hashes and oracle were pinned at `6090db6576d1ecbc66e2fd6b69d294901551ab34`. The source reservation CLI and alpha/beta fixtures remain at `b870f10ef4afa80dd12fb4c5bc7e7ed67240c7ad`. All five tests initially failed when the checkpoint CLI was absent and all five passed after implementation. [Plan](PLAN.md) · [Frozen sources](FREEZE-SHA256SUMS) · [Red](red.log) · [Verification](verification.log)

Two fresh replays produced identical results at SHA-256 `d1919c6882350dc23264df339148e43b171a280bf88789101ad3c0d0a12b3e20`. The independent alpha checkpoint accepted the appended beta reservation. The newer checkpoint refused an alpha-only rollback and a copy whose later nonce binding differed. An unchanged receipt did not mask a changed reservation binding in the dedicated unit test. Both descendants satisfied the common older checkpoint, even though both had reserved the same later nonce in different cohorts. Their observed checkpoint digests differed. [First machine-readable result](first.json)

The check needs a fresh pin held outside the journal owner's restore path. A valid older checkpoint supplies a witnessed minimum and leaves later fork selection open. Actual checkpoint publication, coordinator authorization, cross-host ordering, independent meter completeness and a real physical attempt are outside the local fixture. Verification opened the disposable copies in SQLite read-only mode and produced no reservation.

## Reproduce

Use Python 3.12.4 and SQLite 3.54.0. The original clean runs are under `/private/tmp/agentcottage-nonce-anchor.rr5aos`.

```sh
set -eu
cd docs/research/development/attempt-nonce-anchor
shasum -a 256 -c FREEZE-SHA256SUMS
timeout 60 python3 -B -m unittest -v test_anchor
scratch=$(mktemp -d)
for run in first replay; do
  bash replay.sh "$scratch/$run"
  cmp first.json "$scratch/$run/summary.json"
done
shasum -a 256 -c SHA256SUMS
```

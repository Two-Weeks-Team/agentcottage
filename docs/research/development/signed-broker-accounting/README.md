# Signed fixture accounting cross-check

A project-internal development audit of the signed response archive at `11399d17072849504ce3c9c499000198b1b8e955`. The audit plan and literal unit oracle were pinned before the full archive was measured at `2c80390f1cd1afeee91801661a80d73935677039`. The input contains an existing public synthetic rehearsal. [Plan](PLAN.md) · [First result](first.json) · [Manifest](SHA256SUMS)

All 58 serialized signed dispatch records reconciled as a multiset with 58 charged fixture meter occurrences. This preserves four invalid responses, two timeouts and two unrecorded responses, each with one charge. All 58 raw request hashes and all 58 launcher nonces were unique. Every request used the same case-directory digest. The requests used nine distinct combinations of scope, sequence, channel and endpoint, each of which repeated. Three combinations had different reply digests and outcomes across occurrences.

The serialized meter names 19 contexts. Even when the audit includes the reply digest, decoder exit and outcome in the matching tuple, 51 of 58 occurrences have multiple matching contexts. Group reconciliation therefore leaves their individual arm and condition attribution unresolved. The fixture harness supplies execution order and writes both records. A confirmatory physical-attempt receipt needs a custody-pinned assignment and an independent meter that both identify the same request digest and nonce. Request uniqueness by itself provides no evidence that a nonce was consumed once or that all pre-run, failed or retried contacts were captured. The 58 charges describe a development rehearsal across controls and arms. The H1 18-of-26 primary decision rule and attribution for future four-arm comparisons retain their original scope.

## Commands and exits

Python 3.12.4. Red exited 1 with the audit module absent. Green and the subsequent refactor each passed all five unit tests. The first, replay and post-refactor JSON matched byte for byte at SHA-256 `b34974315b75fd6ce67a66eb91f0ebdaa67d8534316f043b4337638cfdd27236`. A one-byte change to the input archive exited 2 before emitting results with `pinned rehearsal archive digest differs`. [Red log](red.log)

```sh
set -eu
study=docs/research/development/signed-broker-accounting
checkout=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
scratch=$(mktemp -d)
git -C "$checkout" show \
  11399d17072849504ce3c9c499000198b1b8e955:docs/research/development/signed-broker-reply/first.tar.gz \
  > "$scratch/author-first.tar.gz"
(cd "$study" && python3 -B -m unittest -v test_audit)
for result in first replay; do
  python3 -B "$study/audit.py" "$scratch/author-first.tar.gz" > "$scratch/$result.json"
  cmp "$study/first.json" "$scratch/$result.json"
done
cp "$scratch/author-first.tar.gz" "$scratch/changed.tar.gz"
printf '\n' >> "$scratch/changed.tar.gz"
run_rc=0
python3 -B "$study/audit.py" "$scratch/changed.tar.gz" > "$scratch/changed.stdout" \
  2> "$scratch/changed.stderr" || run_rc=$?
test "$run_rc" -eq 2
test ! -s "$scratch/changed.stdout"
shasum -a 256 -c "$study/SHA256SUMS"
```

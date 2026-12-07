# M2 request deadline and historical recovery

This project-internal development review used the unchanged signed M2 library at `5a2a4e7c2dd55adeadb7509e448021c6923f308b`, tree `975d9ef55dc647cd0c7bf64f50822042c748c1c5`. The M2 package matches `aee851c8e3a3714a056a48d5325200a960f596fc`. The [plan](PLAN.md) and [scratch probe](probe.rs) were pinned before execution at `3e86920d647b817ca6329d49296156f01bbfdd02` and `930f69fc8179c2d8fdda78f131c6170e5ac84d4d`. Each clean archive ran one additional focused test with 18 pre-existing library tests filtered. The previous release verification covers the unmodified 22-test package. [Locked release record](../release-preflights/README.md)

| Phase | Observed local fixture state |
| --- | --- |
| Short request expired, never applied | Application refused. The origin stayed held, the receiver stayed prepared and its target remained at baseline. The original start recovered byte for byte. |
| Short request expired, already applied | Reopening the receiver returned replay with one prior effect. The observer read the correct after bytes and settled after the request deadline. The successor accepted and returned its receipt during the remaining anchor lease. |
| Full anchor expired, scratch target changed separately | The original start and accepted handoff pair recovered byte for byte. New handoff authorization refused. Receiver replay preserved the changed file and made zero additional writes. A new observer read refused and the historical settlement persisted. |

The scratch handoff reflects the active lease, while the historical receipt records what was previously committed. Receiver replay reports the stored journal phase. Confirmation of current target content requires the scoped observer's fresh read-back. The unrelated scratch drift is a negative-control setup change. The fixture uses a five-second signed request within a 20-second lease, with explicit wall-clock checks at both boundaries. The pilot's signed request limit, route timing, typed transport, authenticated identities and real effect and successor retain their existing gates. The project inventory still reports no attached pilot agent in the sampled metadata. [First structured outputs](first.jsonl) · [Read-only registration receipt](metadata.json)

## Reproduce

Use Rust/Cargo 1.95.0 on local macOS. Both clean exports ran the same focused library test, exited 0 and emitted exactly the same three structured rows. One fixture checked non-application, one checked a single application and its recovery. The metadata check reused the existing read-only script. [First command and exit](first.log) · [Repeat command and exit](repeat.log)

```sh
set -eu
review=docs/research/evidence/independent/m2-deadline-recovery
scratch=$(mktemp -d)
head=5a2a4e7c2dd55adeadb7509e448021c6923f308b
git -C ../hypothesis-validation archive "$head" -- docs/research/m2-rehearsal > "$scratch/exact.tar"
probe=tests::review_request_deadline_preserves_historical_replay_and_current_readback
for run in first repeat; do
  mkdir "$scratch/$run"
  tar -xf "$scratch/exact.tar" -C "$scratch/$run"
  m2="$scratch/$run/docs/research/m2-rehearsal"
  printf '\n' >> "$m2/src/tests.rs"
  cat "$review/probe.rs" >> "$m2/src/tests.rs"
  timeout 55 cargo test --locked --offline --manifest-path "$m2/Cargo.toml" \
    --target-dir "$scratch/$run/target" --lib "$probe" -- --exact --nocapture > "$scratch/$run.log" 2>&1
  rg '^\{"' "$scratch/$run.log" > "$scratch/$run.jsonl"
  cmp "$scratch/$run.jsonl" "$review/first.jsonl"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

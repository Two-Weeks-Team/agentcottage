# Comparator child-input capture rehearsal

The project-internal development check launched the exact locked schedule-broadcast binary on disclosed root `public-closure-0`. Its three reached reply inputs matched the individually pinned bytes from the shared broker capture. The startup and terminal matched their previous bytes. All three contacts were charged. The real executable served as a designated stand-in, and the report carries zero independent-comparator credit. [Capture](evidence/first-capture.json) · [Verification report](evidence/first-report.json) · [Input contract](contract.json)

The two test methods passed the observed run and all ten separately rehashed refusal controls. A normalized declaration, rewritten reply, omitted input, swapped dispatch, startup with a preloaded reply, changed executable, changed adapter, cross-run substitution, missing terminal and Boolean dispatch ordinal each produced exit 2 and empty stdout. Before the literal dispatch check, the Boolean ordinal was accepted because parsed Python dictionary equality treats `true` and `1` as equal. Literal request comparison closes that ambiguity for this pinned framing mode. Both the first capture and first report reproduced byte for byte from a clean archive. [Literal oracle](oracle.json) · [First red](evidence/red.log) · [First green](evidence/green.log) · [Dispatch red](evidence/dispatch-red.log) · [Refactor](evidence/refactor.log) · [Exact archive replay](evidence/archive.log)

The launched policy, driver and captures are local synthetic records. The launch wrapper observes the exact frames it writes and reads for this pinned child. In a future authorized comparison, the operator retains ownership of the executable and adapter. A separate authorized observer needs to pin the actual launch and child input, reconcile each permitted response to that interface's literal translation, and bind output, exits, contacts and custody to the assigned run. The existing normalized-only declarations retain zero observed comparator inputs. [Comparator interface handoff](../../evidence/independent/stage1-comparator-interface/README.md)

## Reproduce

The fixture and oracle were pinned at `3773b133616ec5f08bae04430f7078ad9cb7b5bf`. The second failing test was executed at `06d2850`. The final executable capture and tests ran from `101c79805fe40641e47cb449125dbbc027359998`. Python 3.12.4 and cryptography 48.0.0 match the existing inline driver. Use the previously qualified `r2-stage1` binary matching `contract.json`. [Locked binary preparation](../../evidence/independent/release-preflights/README.md#stage-1) · [Checksums](SHA256SUMS)

```sh
set -eu
lane=docs/research/development/comparator-child-capture
broker="$PWD/docs/research/evidence/independent/stage1-shared-development-broker/first.tar.gz"
repo="$PWD"
modern=/path/to/r2-stage1
scratch=$(mktemp -d)
git archive 101c79805fe40641e47cb449125dbbc027359998 -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
exact="$scratch/$lane"
timeout 20 python3 -B "$exact/capture.py" "$repo" "$modern" "$broker" "$scratch/capture"
capture="$scratch/capture/capture.json"
sha=$(shasum -a 256 "$capture" | cut -d ' ' -f 1)
timeout 20 python3 -B "$exact/verify.py" "$broker" "$capture" "$sha" > "$scratch/report.json"
timeout 20 python3 -B "$exact/test_verify.py" "$broker" "$capture" -v
cmp "$exact/evidence/first-capture.json" "$capture"
cmp "$exact/evidence/first-report.json" "$scratch/report.json"
(cd "$lane" && shasum -a 256 -c SHA256SUMS)
```

The stored command transcripts trim trailing display whitespace from test and shell tracing. The captured stdin and stdout frames retain their original bytes inside `first-capture.json`.

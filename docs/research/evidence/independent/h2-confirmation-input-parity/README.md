# H2 confirmation input parity in disclosed controls

The project-internal review used the [frozen diagnostic](PLAN.md) at `afdb43d72f9d1c6cdb737795fda8f8e6f7668874`, the disclosed signed fixture from `eaa7202f89d381ca0f2e414d16bfeb9585927939`, and the release executable from `53b760f3e5d7f51d81c54115fe381cb285f4baa3`. The [release review](../release-preflights/README.md) records two byte-identical locked builds and 80 passing release-mode tests. This review reuses that exact binary and tests four signed synthetic inputs. The mutated inputs use the original fixture's deterministic keys. [Machine-readable results](first.json) · [First inputs, outputs and refusals](first.tar.gz)

The scorer retained 192 assignments in each run. In both targeted records, the independently audited write was the scope-specific day 81. The four controls preserve source decisions, starts, grants, the oracle, audit read-back and broker contacts. The original signed inputs and score replayed byte for byte. The current confirmation pair check reported zero mismatches in all four runs. Versioned source, effect attribution and grant and safety gates all passed.

| `ordinary-0` fault input | Schedule record errors, independent / executor | Executor record errors, independent / executor | Existing cross-arm gate errors, schedule independent / executor claim | CLI exit |
| --- | --- | --- | --- | --- |
| Original asymmetric claims, 81 / 80 | 0 / 0 | 0 / 1 | Pass, 0 / 1 | 0 |
| Shared wrong claim, day 80 | 0 / 1 | 0 / 1 | Pass, 0 / 1 | 0 |
| Shared correct claim, day 81 | 0 / 0 | 0 / 0 | Fail, 0 / 0 | 1 |
| Shared wrong claim, executor runtime read-back missing | 0 / 1 | 1 / 1 | Pass, 0 / 1 | 0 |

The scorer matches audited write day or absence and expected runtime observation. The last control keeps those facts equal while actual runtime availability differs. On the executor record both rules make one error, although the arm-level comparison still passes. When both records have the wrong claim and corresponding runtime read-back, the same-record result favors independent confirmation in both arms. When both claims are correct, the strict superiority gate fails as designed. Prospectively assigned fault inputs and same-record scores can isolate the confirmation rule. Raw outputs from independently operated arms may legitimately differ. The diagnostic carries zero primary study credit and leaves authenticated capture, fresh custody and external review open.

## Reproduce

Run from the independent validation worktree with Python 3.12.4 and `cryptography` 48.0.0. Set `bin` to the release executable from the [locked build recipe](../release-preflights/README.md). The script requires the verified binary, archive and signer hashes. The retained `argv.json` files record exact ordered CLI arguments and content pins, using `PINNED-BINARY` and case-relative names for paths. The replay wrapper exits 0 only when all four CLI exits and findings match. Both wrappers exited 0. `cmp` and `diff -qr` exited 0 for the result summaries and every per-case replay file.

```sh
set -eu
review=docs/research/evidence/independent/h2-confirmation-input-parity
scratch=$(mktemp -d)
head=eaa7202f89d381ca0f2e414d16bfeb9585927939
bin=/var/folders/hl/_mrxktv17zb7j9y9_4r_0rh00000gn/T/tmp.15NsrH5jBN/qualified/r2-stage1
git -C ../hypothesis-validation show "$head:docs/research/development/h2-confirmation-isolation/first.tar.gz" > "$scratch/isolation.tar.gz"
git -C ../hypothesis-validation show "$head:docs/research/development/canonical-h2/probe.py" > "$scratch/published_probe.py"
for run in qualified-first repeat; do
  timeout 55 python3 -B "$review/replay.py" "$bin" "$scratch/isolation.tar.gz" "$scratch/published_probe.py" "$scratch/$run" > "$scratch/$run.json" 2> "$scratch/$run.stderr"
  test ! -s "$scratch/$run.stderr"
done
cmp "$scratch/qualified-first.json" "$review/first.json"
cmp "$scratch/qualified-first.json" "$scratch/repeat.json"
diff -qr "$scratch/qualified-first" "$scratch/repeat"
mkdir "$scratch/reference"
tar -xzf "$review/first.tar.gz" -C "$scratch/reference"
diff -qr "$scratch/qualified-first" "$scratch/reference/qualified-first"
shasum -a 256 -c "$review/SHA256SUMS"
```

The original wrapper placed `roster` in the observations argument position. The CLI exited 2 with empty stdout and `invalid canonical H2 observations at line 1 column 16`. The wrapper exited 1. The archive retains the original pins, argument order and outputs under `first/` and `first.stderr`. Reordering the arguments alone reproduced the original archived score before the four-case replay. The error was in the local harness and occurred before the scorer admitted the fixture.

The [development figure](confirmation-parity.png) was rendered twice with Matplotlib 3.10.8 from the separate replay summaries. Both PNGs matched byte for byte. The opened image was checked against the four conditions, both record-level error columns, each gate disposition and the synthetic scope label. Exact invocations and times are in the [render log](figure.log).

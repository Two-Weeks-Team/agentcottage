# Independent H1 source-admission review

The [independent plan](PLAN.md) was frozen at `8697b8e692f254a4fc13e6381475ba220b9d6e58`. It names initial implementation `8df7e079ebfeda144b7f8cc4381b99b30ffac040`. The follow-up review covers exact evidence head `4a5d20c619c73ac5f4574565d1ba3c035550a663` and implementation `f6b3b69b5f45b1e0b01bae5126b89b63317d4c81`. Their three tested crates are identical. The source evidence manifest matched all 26 entries, with SHA-256 `2575094c98a5f487b047ec779437df27b71aa0d9b2b27abcdc13e2040111a83f`.

## Source and modern child-input checks

Both clean archives passed 119 locked offline tests, comprising 72 R2, 19 M2 rehearsal and 28 H3 tests, plus format and strict Clippy. On the latest evidence head, each of two source replays and two subprocess replays matched its published archive byte for byte. The valid supplied cell retains 96 confirmed physical attempts, 94 verified policy replies, 48 accepted process records and 12/12 exact candidate decisions. The other 143 assigned profiles are missing. The preregistered submitted-source substitution under transport-only admission returned 11/12. With source admission it withheld the report with `terminal_mismatch`, while preserving all 96 attempts and identical independent source and transport records. A shared observer identity exited 2 with empty stdout.

The two observed disposable Rust child processes were candidate and schedule broadcast. Each issued one scheduled dispatch and finished with day 80 and exit 0. Their raw startup, dispatch, adapter input, child input and terminal SHA-256 values are retained in [observed-processes.json](observed-processes.json). The score reports two `checked_modern_processes` alongside 46 generated companion transcripts. Changing only the projected child input withheld the comparison with `child_input_mismatch`, checked one modern process successfully and retained 96 confirmed attempts. The valid partial and withheld study reports both exit 1. The process capture covers a one-route disposable development case.

## Independently generated disagreement controls

The [matching control](first.json) keeps the one unrecorded candidate root unresolved while admitting 48 process records. Its transport-only run returns the same partial comparison. In each variant the delivered endpoint reply is bound to the identical request, while the independent transport and metering records retain their original disposition. The verifier reports exactly one `disposition_mismatch` for that run. It keeps 47 admitted process records and all 96 confirmed physical attempts, withholds the report and exits 1 with empty stderr.

| Independently metered disposition | Authenticated reply | Confirmed attempts | Comparison |
| --- | --- | ---: | --- |
| Explicitly empty | Delivered | 96 | Withheld |
| Timeout | Delivered | 96 | Withheld |
| Unrecorded | Delivered | 96 | Withheld |

[Initial implementation result](initial.json) · [Latest implementation result and input pins](first.json) · [First supplied variants, stdout, stderr and exits](first.tar.gz)

The synthetic verifier checks transport and source consistency across distinct fixture roles. An actual study must establish who operated the subprocess, which executable and adapter were used, what exact bytes the process consumed and the authenticated capture for each eligible arm. Common-adapter records have their own count and evidentiary boundary. Independent comparator operation, fresh sealed four-arm evidence, independently validated real costs, H2 execution and effect receipts, native M2 and human H3 remain open.

## Commands and exits

Use Rust and Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. [replay.sh](replay.sh) contains the exact latest archive, build, manifest, replay and comparison commands. The independent execution of the complete script and its comparison against the retained archive both exited 0. The reported scorer exits of 1 for the partial and withheld fixtures and 2 for shared role refusal are retained in the public and independent replays. Logs are under `/private/tmp/agentcottage-source-review-full.XRGscZ`, `/private/tmp/agentcottage-h1-source-head.ozaibt` and `/private/tmp/agentcottage-h1-source-disposition.u86DKT`. The reviewer's first construction of the initial archive omitted one public compile-time fixture, `h1-signed/signed.fixture.json`, and `cargo test` exited 101. Adding that file from the same exact head resolved the packaging error. [Initial diagnostic](initial-archive.log) · [Exact reviewed heads, exits and counts](receipt.json)

```sh
set -eu
review=docs/research/evidence/independent/h1-source-disposition
scratch=$(mktemp -d)
bash "$review/replay.sh" "$scratch"
mkdir "$scratch/independent-reference"
tar -xzf "$review/first.tar.gz" -C "$scratch/independent-reference"
diff -qr "$scratch/independent-reference" "$scratch/independent-first"
shasum -a 256 -c "$review/SHA256SUMS"
```

The latest underlying source replay summary SHA-256 is `1965cb487620057ae90ad3fa3b0ab677b91013d89cb46597c3494580e58fd4ea`. The latest subprocess replay summary SHA-256 is `0937714ee11e0540e09b6f03b0c3d8798e335075bb65bba690c9f4d284eb02eb`. The initial and latest independent replays each matched a second run. Their summaries are `b9098de4caee94e789bb544bef76c43dfe783619c1cb25176264890c9673b8f7` and `40936a9a7b839441b0b5bbe8d0784cc4180ac5bff9cac105eafb059faa8beb8e`. The saved independent output archive is `c585166b1ed4eea3b7061f661482f172a1ff5ab5ccf4407b6fea0d15e27edc10`.

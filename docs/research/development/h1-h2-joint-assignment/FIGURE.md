# Reviewed shared inquiry and effect figure

The figure summarizes the original public synthetic score at evidence
head `d69e1222d8840679f6dd5fb28112e2d82f91c818` in [draft PR #32](https://github.com/Two-Weeks-Team/agentcottage/pull/32).
The [figure receipt](figure-evidence.json) pins the archived
`joined/stdout.json` member, the exact originating terminal from
`joined/source.json`, and the output PNG. The selected day comes from
that terminal. Its bars use the recorded charge totals from the one
admitted profile and the independently classified read-backs across
all four fixture arms. The read-back bar keeps the unresolved case in
the assigned denominator.

![Charged contacts and independent read-back for the synthetic profile](shared-inquiry-and-effects.png)

## Independent verification

The project coordinator reviewed the exact evidence head in Orca
receipt `msg_2c2be2c09080`. The reviewer checked all 19 source and
evidence hashes, replayed the exact build and original archive, and
verified all 97 joint signatures and 48 exact originating terminals.
The independent review had zero Critical, Important and Minor findings.
The review scope covers the synthetic evidence and its replay. The
author rendered and inspected the supplemental image from that score
and reproduced the figures and receipt byte for byte. The renderer
reads the archived score and writes a new PNG and JSON. The chart
uses the disclosed synthetic run ID in its accompanying receipt.

## Reproduce the figure

Run at the repository root with the existing offline Matplotlib
3.10.8 cache, Python 3.12 and the pinned fixture archive. The shell block verifies
both manifests and matches the generated image and JSON bytes.

```sh
set -eu
study=docs/research/development/h1-h2-joint-assignment
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
shasum -a 256 -c "$study/FIGURE-SHA256SUMS"
timeout 20 uv run --offline --no-project --python 3.12 --with matplotlib==3.10.8 python -B \
  "$study/render.py" "$study/first.tar.gz" "$out"
cmp "$study/shared-inquiry-and-effects.png" "$out/shared-inquiry-and-effects.png"
cmp "$study/figure-evidence.json" "$out/figure-evidence.json"
```

First render of the retained PNG was recorded at 2026-12-07 19:10:02 UTC.

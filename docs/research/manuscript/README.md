# AgentCottage manuscript versions

| Version | Source and PDF | Evidence cutoff |
| --- | --- | --- |
| 1.0 | [Source](AGENTCOTTAGE.md) · [8-page PDF](../../../output/pdf/AgentCottage-Manuscript.pdf) | The sealed R2 and R2.1 results and readiness checkpoint at `7ecedc18bec922125d316eacadfc3e9ba96867d7`. Original source and PDF at `cc68212672b6daa7d9d12aa8f1f775d2b7b62b54`. |
| 1.1 | [Source](AGENTCOTTAGE-V1.1.md) · [10-page PDF](../../../output/pdf/AgentCottage-Manuscript-v1.1.pdf) | Historical results plus the independently checked synthetic H1 reply-assembly profile, later H2 effects development evidence, H3 cost-tail stress model and local M2 run order through `aa65608db1d0cf4f9555a5027b1f3a995f4e25db`. |

The updated paper preserves the sealed H1 failure and the fixture scope of
H2. It records the new H1 conditional development result and the missing
requirements for independent operation, the paired target effect and real
H3 measurement. Its chart embeds the existing [replay-derived figure](../development/h1-inline-relay/h1-inline-relay.png).

## Reproduce the PDF

Use macOS with the recorded Georgia and Arial fonts under
`/System/Library/Fonts/Supplemental`, Python 3.12.4, Markdown 3.10.2,
ReportLab 4.4.7 and Pillow 13.0.0. Run in a clean export from the repository
root. Use an existing interpreter with those packages.

```sh
set -eu
paper=docs/research/manuscript
out=$(mktemp -d)
shasum -a 256 -c "$paper/PAPER-V1.1-SHA256SUMS"
SOURCE_DATE_EPOCH=1796688000 python "$paper/render.py" "$out/v1.1.pdf" \
  --source "$paper/AGENTCOTTAGE-V1.1.md" --flow-appendix
cmp "$out/v1.1.pdf" output/pdf/AgentCottage-Manuscript-v1.1.pdf
python "$paper/render.py" "$out/v1.0.pdf"
cmp "$out/v1.0.pdf" output/pdf/AgentCottage-Manuscript.pdf
pdfinfo "$out/v1.1.pdf"
```

Both byte comparisons passed on the recorded macOS environment at review
preparation. Poppler rendered all ten v1.1 pages and placed the original
rendered figure on page 6 at 214 ppi. Every page, the table edges and the
full figure were inspected. The scientific reproduction commands and
their input scope remain linked inline at each result and in Appendix A.

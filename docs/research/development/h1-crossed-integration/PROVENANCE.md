# Condition provenance before public crossed scoring

Development evidence · 2026-12-07

Independent review at
`3993ff1:docs/research/development/crossed-intake-audit/README.md`
found that the crossed scorer alone accepted records from a complete
registry condition when the matching policy, ledger and outcome rows
were copied together into the unavailable condition. The former engine
scored 16 frozen R2.1 contacts under that substituted label. The cell
remained inconclusive because the independent comparator was absent.
The independently authored audit at `64b1359` refused the substitution
against the original captured conditions.

The scoring entry at `6f0941d4cf1426b11d4493c9985feec4903f036f`
invokes that exact independent audit first. It snapshots its public
inputs in a private temporary directory and uses the same run digest
for admission and scoring. The preserved baseline audited 5,184
arm/root observations over 144 profiles and 99 primary cells. It
reproduced the original score bytes twice, with conditional full score
exit 1. The substituted condition exited 2 before scoring and produced
empty stdout. [Result](provenance-first.json) · [Commands](provenance-verification.log)

This wrapper pins the published development plan, oracle and captured
conditions. Fresh primary custody must choose its own authenticated
sources and pin the benchmark comparator, observations and scorer
before access. The local run still has three observed arms and all
99 primary cells remain inconclusive.

## Reproduce

Use an exact project archive and Rust and Cargo 1.95.0 with Python 3.

```sh
study=docs/research/development/h1-crossed-integration
shasum -a 256 -c "$study/PROVENANCE-SHA256SUMS"
out=$(mktemp -d)
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
git show 64b1359:docs/research/development/crossed-intake-audit/audit.py > "$out/audit.py"
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/scorer"
binary="$out/scorer/debug/agentcottage-research"
python3 -I -B "$out/audit.py" "$out/reference" docs/research/development/h1-stream-ledger/first.tar.gz \
  "$binary" "$out/probe" > "$out/independent.json"
status=0
sh "$study/score-with-provenance.sh" "$out/verified" "$binary" "$out/audit.py" \
  "$out/reference" "$out/reference/runs.json" > "$out/score.json" || status=$?
test "$status" = 1
cmp "$out/score.json" "$out/reference/score.json"
status=0
sh "$study/score-with-provenance.sh" "$out/refused" "$binary" "$out/audit.py" \
  "$out/reference" "$out/probe/registry-condition-substitution.json" > "$out/rejected.json" || status=$?
test "$status" = 2
test ! -s "$out/rejected.json"
```

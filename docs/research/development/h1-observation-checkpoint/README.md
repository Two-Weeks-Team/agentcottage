# First observation checkpoint for H1 comparison admission

The signed development receipt commits the exact disclosed observation bundle before its first score-open event. The verifier takes the first receipt hash through a separate input and validates the signed scope, a continuous sequence, and exactly one opening. A required retrospective audit also takes a separately pinned current history. Changes to the first witnessed entries or later conflicts withhold the current numerical result while retaining the first digest and a separately labeled replay when its bytes are available. Known source or grant failures remain visible when receipt or scope validation fails. [Frozen first design and oracle](PLAN.md) · [Retrospective scope extension](AUDIT-FOLLOWUP.md)

| Control | First replay | Current comparison |
| --- | --- | --- |
| Recorded capture or duplicate of the same digest | 18/26 | Admitted |
| Alternate signed capture presented against recorded first digest | Unavailable from the supplied input | Withheld |
| Distinct capture digests before score opening | Unavailable | Withheld and both digests retained |
| Capture published only after opening | Unavailable | Withheld |
| Different capture after opening or changed witnessed prefix | 18/26 | Withheld |
| Audit lacks the required current history | 18/26 | Withheld |
| Audit supplies a valid matching current history, including a journal with no new entries | 18/26 | Admitted in the fixture |
| Separately committed empty registry selected first | 16/26 | Admitted in the conditional counterexample |

The modeled receipt writer uses a distinct public fixture key. The signed archives are generated from frozen input labels with that public fixture seed, and the output holds the literal receipts, pin values and role scope. No authorized publication service, independent real timing, new sealed study or representative H1 workload was exercised. This verifies admission relative to an independently retained first and, when required, current digest. The separate empty-registry result demonstrates that the chosen digest alone cannot establish complete physical capture. The applicable real workflow still requires an independently authorized capture boundary, contemporaneous receipt retention and a score process bound to the same immutable input. [First report and preserved findings](first.json) · [First signed receipts](receipts.json) · [Retrospective report](audit.json) · [Retrospective signed receipts](audit-receipts.json)

The preliminary Red had 13 failures including four with a placeholder report-label mismatch. With the label projected from the supplied evidence, Red retained nine substantive checkpoint failures. The separately frozen audit Red exposed two further failures. The final clean archive passed two test methods covering 18 controls and the four prior observer-join tests. Both machine reports and both receipt sets replay byte-identically and the PNG matches its exact renderer. [Preliminary Red](first-red.log) · [Checkpoint Red](red.log) · [Audit Red](audit-red.log) · [Exact commands and exits](verification.log)

The independent reviewer found that using exactly the first receipt bytes and pin as the current input also admits 18/26. Zero added entries are valid when the register stayed quiet. A reused historical checkpoint can have identical bytes. To establish freshness, independently acquire the current state with a fresh audit challenge or a verified time-bound read-back. The local verification does not establish when the digest was acquired. [Quiet-history control](quiet-history.json) · [Independent exact-head review](../../evidence/independent/h1-observation-checkpoint-review/REVIEW-RESPONSE.json) · [Operating handoff](OPERATING-HANDOFF.md)

![Seven synthetic checkpoint outcomes with first and current results](checkpoint.png)

## Reproduce

Use Python 3.12.4, cryptography 48.0.0 and Matplotlib 3.10.8 with DejaVu Sans. The code and figure head is the same each time. The historical disclosed transport input is fetched as a local Git object.

```sh
set -eu
lane=docs/research/development/h1-observation-checkpoint
join=docs/research/development/h1-observer-cost-join
prior=docs/research/evidence/independent/h1-transport-coverage
head=f81a347093321992ef5bef814fba92d4055ab9b7
source=dd5f82e028a369d8374ffcb0aab15e492ba923f5
source_path=docs/research/development/h1-transport-coverage/first.tar.gz
scratch=$(mktemp -d)
git archive "$head" -- "$lane" "$join" "$prior" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
git cat-file blob "$source:$source_path" > "$scratch/source.tar.gz"
printf 'ae74e7b453438fd6d1dbfefc54d90e2a9ebb109c3f9fcf4d13526794c7995297  %s\n' "$scratch/source.tar.gz" | shasum -a 256 -c
mkdir "$scratch/reference"
tar -xzf "$scratch/source.tar.gz" -C "$scratch/reference"
cd "$scratch/$lane"
AGENTCOTTAGE_DISCLOSED_TRANSPORT="$scratch/reference" timeout 12 python3 -B -m unittest -v test_checkpoint
timeout 15 python3 -B replay.py "$scratch/reference" --receipts "$scratch/receipts.json" > "$scratch/first.json"
timeout 15 python3 -B replay.py "$scratch/reference" --audit --receipts "$scratch/audit-receipts.json" > "$scratch/audit.json"
cmp "$scratch/first.json" first.json
cmp "$scratch/audit.json" audit.json
cmp "$scratch/receipts.json" receipts.json
cmp "$scratch/audit-receipts.json" audit-receipts.json
timeout 45 python3 -B render.py "$scratch/first.json" "$scratch/audit.json" "$scratch/figure.png"
cmp "$scratch/figure.png" checkpoint.png
```

The quiet-history review control is separately reproducible. From the same checkout root and using the disclosed extraction above, replay it at exact supplemental head `62a7b8db3be9cfdf5b6a38471c2deda96e1f1de6`. [Supplemental commands and exit](supplemental-verification.log)

```sh
supplemental=62a7b8db3be9cfdf5b6a38471c2deda96e1f1de6
mkdir "$scratch/supplemental"
git archive "$supplemental" -- "$lane" "$join" "$prior" > "$scratch/supplemental.tar"
tar -xf "$scratch/supplemental.tar" -C "$scratch/supplemental"
timeout 12 python3 -B "$scratch/supplemental/$lane/check_quiet_history.py" "$scratch/reference" > "$scratch/quiet-history.json"
cmp "$scratch/supplemental/$lane/quiet-history.json" "$scratch/quiet-history.json"
```

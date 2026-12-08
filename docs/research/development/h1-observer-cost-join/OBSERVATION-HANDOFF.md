# Admission of a closed observer record

A separately pinned observation digest detected identity swaps and common omissions in the disclosed observer fixture. Both signed observer alternatives in that archive have identical scope, observer roster, plan, launch assignments, route-stream bytes, window and registry stop reference. The recorded registry stream contains three dispositions. The alternate registry stream is empty. This comparison is an inspection of already disclosed fixture records. The matching stop reference does not establish which signed set of attempts belongs to the run. [Exact synthetic pins](pins.json) · [Exploratory closure comparison](closure-comparison.json)

For the prospective freeze, identify the enrolled capture operator, authorized channel and endpoint inventory, opening record, ordered attempt capture rules, independently observed stop and durable publication protocol before dispatch. Record the actual signed digest after closure, with its matching authorized scope, in an independent append-only receipt visible before the first score. Pin the observed digest and exact bytes through verifier intake and scoring replay. Separately retain grants, source decisions and adverse events if traffic admission fails.

If separately obtained authorized receipts disagree for the same run and window, retain both and withhold the affected comparative score pending independent adjudication. Preserve the first admitted or invalid attempt and any explained correction as distinct records. An authentic receipt still needs a verified physical capture boundary and complete channel coverage. The historical methods registration, named operator scope and fresh sealed comparison are separate approvals.

Use the same Git checkout and archive extraction as the [reproduction instructions](README.md). From the checkout root, extract the supplemental inspection at its own exact head.

```sh
git archive 5744d96d7edbed210a9472db60c8b67f78bce0e5 -- "$lane/inspect_closure.py" "$lane/closure-comparison.json" > "$scratch/inspection.tar"
tar -xf "$scratch/inspection.tar" -C "$scratch"
timeout 10 python3 -B "$scratch/$lane/inspect_closure.py" "$scratch/reference" "$scratch/source.tar.gz" > "$scratch/closure.json"
cmp "$scratch/$lane/closure-comparison.json" "$scratch/closure.json"
```

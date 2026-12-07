# H3 reconciliation denominator wording

Read-only review of `cae77dbbce9d6ae8cb92c32c3ec32f59cec968a7` against `3fda4fc405bb422df82a0aa80480e00075de4eb2`. The delta changes the workflow README and its manifest line. The pinned source, replay script, first archive and original verification log compare byte-identically across the two heads. All 12 manifest entries verified from the selective archive. The update manifest SHA-256 is `4167207392722831f479b03ba68a3b612cff6e8832550a7d0125ebcd5e2c2401`.

Distinct frozen `(episode_id, slot)` keys give 36 assigned slots. The export contains two, and the private return joins one of those two. Set subtraction produces 34 unsubmitted, one submitted awaiting return and one joined. `pending_assessments` equals one because it counts only the submitted subset. The changed instructions match those existing bytes. The prior evaluator-authentication, durable close and unblind, rubric and observed field-evidence findings stay open. [Initial exchange review](README.md)

```sh
set -eu
author=$(cd ../hypothesis-validation && pwd -P)
head=cae77dbbce9d6ae8cb92c32c3ec32f59cec968a7
parent=3fda4fc405bb422df82a0aa80480e00075de4eb2
scratch=$(mktemp -d)
stage=docs/research/development/h3-blinded-review
git -C "$author" diff --exit-code "$parent" "$head" -- \
  docs/research/h3-feasibility "$stage"/{replay.py,first.tar.gz,verification.log}
git -C "$author" archive "$head" -- \
  docs/research/{GOAL.md,H3-FEASIBILITY-INPUT.md,h3-feasibility,development/h3-blinded-review} \
  > "$scratch/input.tar"
tar -xf "$scratch/input.tar" -C "$scratch"
cd "$scratch"
shasum -a 256 -c "$stage/SHA256SUMS"
mkdir first
tar -xzf "$stage/first.tar.gz" -C first
python3 - <<'PY'
import json
from pathlib import Path

p = Path('first')
def read(name):
    return json.loads((p / (name + '.json')).read_text())

assigned = {(e['id'], c['slot']) for b in read('plan')['blocks'] for e in b['episodes'] for c in b['cases']}
submitted = {(r['episode_id'], r['slot']) for r in read('export')['submissions']}
report = read('steward-result')['report']
joined = {(r['episode_id'], r['slot']) for r in report['cases']}
assert joined < submitted < assigned
assert report['pending_assessments'] == len(submitted - joined)
assert len(assigned) == report['assigned_cases'] == 36
assert (len(assigned - submitted), len(submitted - joined), len(joined)) == (34, 1, 1)
PY
```

The diff, manifest verification and independent key reconciliation exited 0.

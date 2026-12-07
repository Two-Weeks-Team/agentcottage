# Prepared Stage 1 methods commitment

This directory collects the reviewed design and its source commitments for an authorized private methods-only anchor. The pins identify the exact versions considered. The included project-internal review closed the methods findings on draft 0.11. Its final wording correction says that the interim anchor records the methods and grants no operating authority. This preparation is local. The anchor reference and authenticated timestamp are still to be verified.

The prospective comparison keeps four arms, twelve fixed budget roots and a 26-contact schedule broadcast denominator. It defines all 144 crossed profiles, including 99 primary and 45 stress profiles, and excludes startup completeness proofs and reusable proof caches from that cross. A common execution ceiling is a separate executable-freeze value. Source exactness, effect and authorization retain their separate criteria. The complete candidate, comparator and common capture-to-score path remain subject to executable verification and the authorized private freeze. [Reviewed design](../INDEPENDENT-COMPARISON-DRAFT.md) · [Review and correction record](../evidence/independent/2026-12-08-STAGE1-DRAFT10-REVIEW.md)

The methods-only receipt needs the approved private reference and object, the committed file digests, the authenticated timestamp and an independent observation. Keep that receipt's scope separate from the completed experiment freeze. The existing coordinator can substantiate distinct comparator ownership, untouched custody, independent final review and authorized operating access using private references. This directory requires no original case, label, raw trace, actor credentials or participant information. The existing M2 and H3 prerequisites and independent external review remain in effect. [Canonical roadmap](../IMPROVEMENT-GOAL.md)

## Verify the local pins

Run from the repository root. The scope of the historical tag verification is the frozen R2.1 baseline and its original project key.

```sh
set -eu
set -o pipefail
git -c gpg.ssh.allowedSignersFile="$PWD/docs/research/evidence/v2/allowed-signers" \
  verify-tag c5bff0b55be6e37261740082b231c78c7b152300
python3 - <<'PY'
from hashlib import sha256
import itertools
import json
from pathlib import Path
import subprocess

bundle = json.loads(Path('docs/research/methods-commitment/prepared.json').read_text())
for pin in bundle['source_pins']:
    original = subprocess.check_output(['git', 'show', f"{pin['git_head']}:{pin['path']}"])
    assert sha256(original).hexdigest() == pin['sha256'], pin['path']
    assert Path(pin['path']).read_bytes() == original, pin['path']
grid = bundle['study_layout']
profiles = list(itertools.product(range(grid['first_attachment_masks']), grid['erased_witnesses'], grid['direct_registry_states']))
primary = sum(mask.bit_count() <= grid['max_primary_first_attachment_losses'] for mask, _, _ in profiles)
assert len(profiles) == grid['profiles'] == 144
assert primary == grid['primary_profiles'] == 99
assert len(profiles) - primary == grid['stress_profiles'] == 45
assert sum(map(sum, grid['routes_by_stratum'].values())) == grid['broadcast_contacts'] == 26
assert sum(map(len, grid['routes_by_stratum'].values())) == grid['budget_roots'] == 12
assert grid['primary_profiles'] * grid['budget_roots'] == grid['primary_rows_per_arm'] == 1188
assert grid['profiles'] * grid['budget_roots'] == grid['rows_per_arm'] == 1728
assert grid['candidate_contact_cap'] == grid['broadcast_contacts'] * (100 - grid['target_reduction_percent']) // 100
assert len(bundle['arms']) == 4
baseline = bundle['frozen_R2.1']
tag = baseline['signed_tag_object']
assert subprocess.check_output(['git', 'rev-parse', f'{tag}^{{}}']).decode().strip() == baseline['candidate_commit']
assert baseline['binary_sha256'].encode() in subprocess.check_output(['git', 'cat-file', 'tag', tag])
assert bundle['status'] == 'prepared_for_authorized_private_anchor'
assert all(value is None for value in bundle['authenticated_anchor'].values())
print('Verified all Git pins, crossed denominators and the unanchored local status')
PY
```

# Working addendum 04 review packet

The [working manuscript addendum](../../../manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-04.md) covers evidence through `12be64b7d4a184c964d37e82d52126ac9de724c6`. Source `9eec65fc360d266e00f1ab19bfcd39978acb92eb` contains the exact draft and packet selection. The two figures carry labeled synthetic scopes. H1 and H2 prospective comparison, field efficiency, actual M2 and H3 studies, and final external review remain open. [Verification counts](verification.json) · [Independent review request](REQUEST.md)

The private packet contains 44 exact Git files. Eighteen image source pins and 14 direct draft links were checked. Two separate staging and archive builds were byte-identical. All 47 outer, 86 previous and 178 historical manifest entries verified. The previous archive still matches its original digest. Appending one byte to a copied draft fails the outer checksum. The archive includes zero protected originals and adds zero empirical endpoints. [Local packet receipt](packet-receipt.json) · [Commands and exits](build.log) · [Historical preservation and R2.1 renderer replay](preservation.json)

The existing project coordinator completed a separate exact-head review on 8 December 2026 at 02:22:26 UTC. The review recorded zero Critical and zero Important findings. It reproduced both figures, the packet bytes, the 44 source files, all 18 figure pins, 14 links and both outer checksum sets. The H3 review independently built the frozen selector, passed 11 Python and 28 Rust tests and reproduced all 122 files. It confirmed the distinct H1 and H2 judgments, and the H3 repeated and incomplete capture controls. This is a project-internal review. [Exact review response and completion](REVIEW-RESPONSE.json)

## Reproduce the local packet

Run from the independent-validation checkout with access to the approved local prior packet and Python 3.12.4. The output paths below are temporary.

```sh
lane=docs/research/evidence/independent/verification-addendum-04
packer=docs/research/evidence/independent/stage1-shared-development-broker/pack.py
head=9eec65fc360d266e00f1ab19bfcd39978acb92eb
private_dir="$(git rev-parse --absolute-git-dir)/agentcottage-private-review"
scratch=$(mktemp -d)
timeout 35 python -B "$lane/prepare.py" "$PWD" "$head" \
  "$private_dir/AgentCottage-private-review-addendum-03-6930003.tar.gz" "$scratch/stage"
timeout 35 python -B "$packer" "$scratch/stage" "$scratch/replay.tar.gz"
cmp "$scratch/replay.tar.gz" "$private_dir/AgentCottage-private-review-addendum-04-9eec65f.tar.gz"
```

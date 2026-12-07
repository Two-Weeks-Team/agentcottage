# R2.1 historical baseline figure review

2026-12-07 · Project-internal reproduction and visual review · Historical deterministic fixture only.

Artifact commit `b75a91b68c8042c5c69910cc80b7c8df71855513` contains `output/figures/AgentCottage-R21-Baseline.png`, its machine-readable `.json` sidecar and the renderer. The sidecar points to the frozen sanitized source at `911707590b25d3ef649c68aa3000960bfccb7cdc`, first score time `2026-12-07T09:47:53Z`, and R2.1 executable candidate `4a54d16c42006f2ffdcbcfb36e419efa0b325f38`. The working archive and source commit contained the same source bytes.

| Record or artifact | SHA-256 |
| --- | --- |
| `docs/research/2026-12-07-R21-FIRST-RESULT.md` | `b96eb49a63f3bc3fcb56e680cede0689d67563b75d79d1b8eea43f448cf2090c` |
| `docs/research/manuscript/render_r21_evidence.py` | `2c7e08646fc49dba6a3d7a995d39022feeed4f4106a65ea9a4109252673019d4` |
| `output/figures/AgentCottage-R21-Baseline.json` | `6651ce2ee156fffabb4b749e7e83619687215cc73e39729766e8c2555207b965` |
| `output/figures/AgentCottage-R21-Baseline.png` | `f5300be805d56aa270782effc9050f20b70d2a0f82da1904ae0b8c0c7990222b` |

An exact-head archive containing only those four paths ran the following command with Python 3.12.4, Matplotlib 3.10.8, the generator's `Agg` backend, and a separate `MPLCONFIGDIR` in the temporary checkout. The reproduction directory was `/var/folders/hl/_mrxktv17zb7j9y9_4r_0rh00000gn/T/agentcottage-r21-review-d4by_85y`. It was prepared at 12:39:46 UTC. Both outputs were written at 12:40:03 UTC. The command exited 0 and both bytes matched the committed originals. The renderer reported building its font cache.

```sh
/private/tmp/agentcottage-paper-env.R4k98V1o/venv/bin/python3 \
  docs/research/manuscript/render_r21_evidence.py output/figures/AgentCottage-R21-Baseline.png
```

The image shows 19 versus 26 dispatches across 12 budget pairs and labels the 18-unit cap. Its H2 panels show 28 versus 18 exact source decisions out of 32 and zero versus four confirmation errors out of 32, with the four broken down into three unsupported and one missed. The caption identifies the historical fixture, first-score aggregate, exactness 12/12 and observed 26.9% reduction. It supplies the observed panels for H1 budget, H2 source and H2 confirmation only. The theoretical all-proof and alternate missing-proof cost rows remain conditional arithmetic. This reproduction accessed sanitized source, generator and outputs. Fresh holdout, custody, native effect, and live or field conclusions remain unchanged.

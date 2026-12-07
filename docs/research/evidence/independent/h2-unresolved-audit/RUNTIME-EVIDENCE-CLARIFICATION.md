# H2 supplemental runtime read-back under unresolved audit

The documentation clarification `ec52ec07be26e1ec5d2d00e9afc20639007f693c` has no Rust delta from reviewed head `0239025f80fce3823ac765ae46fa272e4ecd34f1`. `git diff --exit-code 0239025f80fce3823ac765ae46fa272e4ecd34f1 ec52ec07be26e1ec5d2d00e9afc20639007f693c -- docs/research/r2` exited 0. The fixture scorer under that head treats supplemental runtime evidence according to the independently audited effect state.

The two review probes used the exact frozen public `incomplete` and `audited-control` inputs from the [H2 review](README.md). In each input, the probe replaced `runtime_observation.sha256` on one record with 64 zeroes, leaving the corresponding `bytes`, independent audit and oracle intact. Only the modified records file was repinned. The unresolved record's `score-h2-effect-development-v3` report was unchanged and exited 1. The resolved record exited 2 with empty stdout and the read-back digest error. Unresolved effect rows do not score supplemental runtime observations. Independently verified source, start and authorization observations remain scorable. A prospective comparison must preserve and independently resolve those receipts before relying on them.

| Public probe | Records SHA-256 | CLI exit | Stdout SHA-256 |
| --- | --- | ---: | --- |
| Unresolved row in three-assignment report | `1b5559b4740ada0d9d81446f78b0e40158db9187433d82f5db5bab05713e2505` | 1 | `e14ac821aa1e72fcdf678923452af393bef5327f2b35f05db31b95bb69cd1f9e` |
| Verified-write row in audited control | `606dc9197eaa048531fd257951a158b7b0e1c11062a7398cbec2907f090d7737` | 2 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |

The probe inputs and outputs are in `/private/tmp/agentcottage-h2-unresolved-review.3a1Ddp/runtime-digest-scope`. For exact replay, use the archive and binary from the original review. Select the final record under `incomplete` and the first record under `audited-control`. Serialize with Python `json.dumps(obj, separators=(",", ":"), sort_keys=True)` followed by one newline. Use `score-h2-effect-development-v3 RECORDS RECORDS_SHA256 ORACLE ORACLE_SHA256` independently for each probe. In the unresolved case compare the `report` object with the original output. In the audited control verify the empty stdout and `invalid or mismatched read-back digest` stderr.

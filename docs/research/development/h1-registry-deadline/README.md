# H1 direct-registry deadline sensitivity

The same disclosed 12-root workload ran through the actual Stage 1 candidate and the signed frozen R2.1 schedule and selective policies. First-attachment loss mask 5 and witness omission 1 stayed fixed. The only new input is the modeled elapsed availability of the four direct-registry responses. Ordinary reply bytes, directory and grant scope, and the literal registry offers stay the same. The mock clock rule admits arrivals strictly before unit 100. At the cutoff or later the legacy policy receives a charged timeout. The literal late offer is retained separately from the child inputs. [Frozen design](PLAN.md) · [Literal oracle](oracle.json) · [Exact source and executable pins](pins.json)

| Direct-registry timing fixture | Candidate | Frozen schedule broadcast | Frozen R2.1 selective | Candidate minus frozen selective |
| --- | ---: | ---: | ---: | ---: |
| All before cutoff | 18 | 26 | 16 | +2 |
| A three-route root at cutoff | 18 | 26 | 19 | −1 |
| A four-route root after cutoff | 18 | 26 | 20 | −2 |
| One of each at or after cutoff | 18 | 26 | 23 | −5 |
| All at or after cutoff | 18 | 26 | 30 | −12 |

Each scenario records four direct-registry dispatches by frozen selective and charges every one. For each dispatched timeout, every frozen child input leaves coverage null even when the unchanged modeled late response would have carried a claim. Available claims appear only after their modeled delivery. The original three executed policies each select 12/12 exact sources and grants per scenario. The candidate retains the same 18-versus-26 broadcast contrast. The selective comparison changes direction with one missed deadline. The common broker profiles with zero, two balanced and four timeouts retain all 288 original input and output files byte for byte. The two one-miss profiles remain separate timing sensitivities. [First machine result](first.json) · [Literal offers and exact process streams](first.tar.gz) · [Replayed figure](registry-deadline.png)

This rehearsal uses a declared timing rule rather than measured transport latency. It carries zero empirical primary or field credit. It uses the earlier resident synthetic evidence and zero extra preparation. The candidate must continue to charge attributable preparation and refresh in other authorized conditions. A complete freeze still needs the actual common time policy, grant, observer and clock coverage, independently operated comparator, untouched custody and final external review. Actual M2 and H3 gates remain open. [Current operating reference check](../../evidence/independent/operating-admission-refresh/README.md)

## Exact reproduction

The design and oracle were frozen at `2a1973377d2ad1c4977dbc958618d6a6703f080f`. Red `a0d271aae3f991c89b57872b28610271773fc97b` exited 1 when the inclusive rule accepted the boundary. Three Python tests cover the five oracle masks and the eight time-bound examples. The initial clean wrappers exposed a transcription error in the copied binary digest and an import name collision before a policy dispatch. Both failures remain in the record. The corrections recovered the exact original signed file and isolated the existing helper imports. The first completed process capture ran `fa90a0a962332d91a87af3790b5d64cf9ea8b15a`. The final clean reproduction `c9ed0bd7b8fa5bf862b53f92761432d1808e3622` uses the same immutable design. Its 663 captured files, summary, deterministic process archive and final image renders matched. [Red](red.log) · [Binary pin control](pin-preflight.log) · [Import control](import-preflight.log) · [First completed run](first-run.log) · [Exact reproduction](verification.log) · [SHA-256 manifest](SHA256SUMS)

Use Python 3.12.4 with cryptography 48.0.0 and Matplotlib 3.10.8, and the [already verified locked binaries](../../evidence/independent/release-preflights/README.md). Rendering used the same-host font cache. Shell output retains exact commands with trailing display whitespace trimmed.

```sh
lane=docs/research/development/h1-registry-deadline
packer=docs/research/evidence/independent/stage1-shared-development-broker/pack.py
head=c9ed0bd7b8fa5bf862b53f92761432d1808e3622
repo="$PWD"
modern=/path/to/r2-stage1
frozen=/path/to/r21-frozen
python=/path/to/fixture-venv/bin/python
scratch=$(mktemp -d)
git archive "$head" -- "$lane" | tar -xf - -C "$scratch"
exact="$scratch/$lane"
(cd "$exact" && timeout 10 "$python" -B -m unittest -v test_deadline)
timeout 95 "$python" -B "$exact/replay.py" "$repo" "$modern" "$frozen" "$scratch/result"
timeout 25 "$python" -B "$packer" "$scratch/result/captured" "$scratch/result.tar.gz"
timeout 25 "$python" -B "$exact/render.py" "$scratch/result/captured/first.json" "$scratch/result.png"
cmp "$lane/first.json" "$scratch/result/captured/first.json"
cmp "$lane/first.tar.gz" "$scratch/result.tar.gz"
cmp "$lane/registry-deadline.png" "$scratch/result.png"
```

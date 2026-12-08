# M2 refusal timing and exact request attribution

The owner signature verifies a denial of a specific revoked preparation at a signed time. It leaves exact request attribution to separate evidence. In the first retained fixture, two requests received byte-identical native refusals in the same second. In the new scratch control, both requests were signed before either was sent to the local authority call. Waiting for a later clock second produced two different owner-signed refusal envelopes. Both signed request intervals still contained both denial times. [Native scope review](../../evidence/independent/m2-expiring-request/README.md) · [Original fixture](../m2-refusal-exchange/README.md)

| Disclosed fixture | Refusal occurrences supplied by the fixture | Unique signed refusal envelopes | Native-compatible request and occurrence pairs | Possible one-to-one correspondences | Verified separate observer bindings |
| --- | ---: | ---: | ---: | ---: | ---: |
| First retained capture, same denial second | 2 | 1 | 4 | 2 | 2 |
| Scratch capture, different denial seconds | 2 | 2 | 4 | 2 | 2 |

The correspondence calculation uses the signed preparation digest and the half-open request time window. The two observed occurrence slots and their separately signed exact exchange records come from the local fixture observer. This conditional calculation leaves both native-only pairings possible in each case. The observer supplies exact pairing evidence under the enrolled synthetic fixture role. The signature does not certify independently operated transport. A separate arithmetic unit control with disjoint signed-time-shaped windows yields one conditional pairing. If one occurrence is missing, the correspondence remains unresolved. [First machine result](first.json) · [First clock-gap capture with public signers](first-clock-gap-capture.json)

Both scratch variants use the original native code and retain the single authorized append before revocation, local read-back, recorded successor and exact recovery of the original start and successor bytes. The refused retries create zero additional effects. The Rust test repeats seven original refusal-attribution controls. OpenSSH separately verifies six native and two observer signatures in each capture. The recorded probe runs entirely in disposable local directories. The first raw clock-gap capture is retained. New timestamp and key material changes later raw captures, while the correspondence and summary JSON reproduce byte for byte. This is disclosed synthetic evidence, with zero live device observations and zero empirical primary credit. The actual offline probe's terminal outcome, separately enrolled observer and actors, paired target effect and authenticated successor recovery remain open.

## Exact reproduction

The [plan and oracle](PLAN.md) were frozen at `1adc34b6944e8498a830bc3d3e533a71a687a6c9`. Red `0f44c47ea11a70135add01d00af787083bd2749b` ran one test and exited 1 because the distinct-byte heuristic returned one possible match where two remained. The unmodified original replay and both clock-gap scratch runs each passed 23 locked offline Rust tests. Four generated correspondence tests passed. The code plus final renderer is `7727ee1dc6951a2413bd84ab2b8d910a36ca6c34`. Use Rust/Cargo 1.95.0, Python 3.12.4, OpenSSH `ssh-keygen` and Matplotlib 3.10.8. The plot font cache may be re-used on the same host. [Original clean replay](original-replay.log) · [First clock-gap replay](first-run.log) · [Clean replay and figure verification](verification.log) · [SHA-256 manifest](SHA256SUMS)

```sh
lane=docs/research/development/m2-refusal-order-audit
head=7727ee1dc6951a2413bd84ab2b8d910a36ca6c34
repo="$PWD"
scratch=$(mktemp -d)
git archive "$head" -- "$lane" | tar -xf - -C "$scratch"
exact="$scratch/$lane"
(cd "$exact" && timeout 10 python3 -B -m unittest -v test_correspondence)
bash -x "$exact/replay.sh" "$repo" "$scratch/replay"
cmp "$lane/first.json" "$scratch/replay/first.json"
timeout 25 /path/to/matplotlib-venv/bin/python -B "$exact/render.py" "$scratch/replay/first.json" "$scratch/replay.png"
cmp "$lane/refusal-correspondence.png" "$scratch/replay.png"
```

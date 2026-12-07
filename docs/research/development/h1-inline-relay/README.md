# Proof assembly within a reached schedule response

Public synthetic development evidence · 2026-12-08

The [prospective plan](PLAN.md) fixed twelve public cases, sixteen
placements of missing first-route attachments and three choices of erased
witness identity. Both locked Rust policies started with byte-identical
neutral directory and trust inputs. After an actual dispatch, the local
broker derived the proof inside the reached endpoint from its resident
snapshot bytes. The broker attached two role-specific fixture signatures
and sent the original ordinary receipt. On routes reached by both
policies, the request and reply bytes matched. The candidate started with
zero proof attachments in every run.

| First-route attachments missing | Profiles | Assembly within a reached reply | Prior separate preparation | Schedule broadcast |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 3 | 16 | 17 | 26 |
| 1 | 12 | 17 | 18 | 26 |
| 2 | 18 | 18 | 19 | 26 |
| 3 | 12 | 19 | 20 | 26 |
| 4 | 3 | 20 | 21 | 26 |

All 33 in-envelope profiles passed the 30% contact criterion
with 16–18 versus 26 calls, a reduction of 30.8–38.5%. In all
48 crossed profiles and both controls, each arm resolved all 12 sources
exactly and made all 12 inquiry-grant decisions correctly. The 15
profiles with three or four missing attachments retained exact decisions
and missed the 30% contact gate.

![Observed charged requests across the attachment-loss cross](h1-inline-relay.png)

The mask-3 control added one actual, separately addressed preparation
call to the same inline route behavior. The control consumed 19 of 26
contacts and missed the reduction threshold. With all proof withheld,
the candidate made the same 26 schedule contacts as broadcast. Both
controls preserve the zero-loss result. The full archive contains
600 case pairs, 1,200 Rust policy processes, 392 local witness preparation
invocations inside reached endpoints, and one separately addressed
preparation invocation. The 392 local invocations have no separate
authority or snapshot endpoint in this fixture. Their exact inputs and
outputs remain available for auditing the boundary.

The prior [separate preparation study](../stage1-batch-delivery/README.md)
retains its archived results. Its no-loss profile had 16 inquiry contacts
and one separately addressed preparation contact, for 17 total. With two
first-attachment losses, 18 inquiry contacts and one preparation contact
gave 19 total. The historical column above includes that preparation
in each row. This experiment changes the delivery and
cost model while holding the public cases and route ordering fixed. The
broker's Rust witness helper reads a full archived witness directory and
snapshot capture, while the inquiry process receives the corresponding
neutral directory. The replay checks normalized directory equality with
the receipt and effect-only fields at their neutral defaults. The broker
helper must reproduce the archived witness statement exactly before
signing or returning it. All offered replies in this rehearsal are
ordinary delivered replies with deterministic proof loss.

The same process controls the resident snapshot captures and both signing
keys in the local test. Deploying this model would require independent
signer custody, current authorized snapshot availability, verified
endpoint operation and full allocation of any acquisition, refresh,
replication and signing requests. Measured latency and fully loaded cost
also remain open. This is a two-arm development result with zero primary
study credit. The 99 four-arm H1 profiles, untouched custody, native
two-Mac execution and real H3 measurements remain open.

## Reproduce

Use Rust and Cargo 1.95.0, Python 3.12.4 with cryptography 48.0.0, and
Matplotlib 3.10.8. The manifest pins both historical public archives,
the imported fixture helper, the new trace archive and the plotting
inputs. Run from the repository root at the pinned review head.

```sh
set -eu
stage=docs/research/development/h1-inline-relay
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
timeout 55 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
mkdir "$out/replay" "$out/reference"
for role in 1 2 3; do
  timeout 55 python3 -B "$stage/replay.py" "$out/target/debug/agentcottage-research" \
    "$role" "$out/replay/$role"
done
tar -xzf "$stage/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
timeout 25 uv run --offline --no-project --python 3.12 --with matplotlib==3.10.8 \
  python -B "$stage/render.py" docs/research/development/stage1-batch-delivery/first.tar.gz \
  "$stage/first.tar.gz" "$out"
cmp "$stage/h1-inline-relay.png" "$out/h1-inline-relay.png"
cmp "$stage/summary.json" "$out/summary.json"
```

[Original public fixture traces](first.tar.gz) · [Summary](summary.json) ·
[Verification log](verification.log)

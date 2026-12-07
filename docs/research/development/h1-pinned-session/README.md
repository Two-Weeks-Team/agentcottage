# Pinned public directory and trust for streamed H1 inquiry

Development evidence · 2026-12-07

The independent PR #15 review at `d2bb763` showed that a broker
could change a route to unreachable and thereby remove it from the
query counts and decisions. This [development protocol](PLAN.md)
was registered at `7bc9f1a`. The clean replay used implementation
`9410fcb672de54ab3d279bc5cf480b0d85c072c4`.

The new `run-resilient-pinned-stream-development` entry point takes
the selected arm and two exact SHA-256 digests from the launcher. The
first broker frame carries JSON strings for the public directory and
trust bytes. Every byte is checked against the corresponding launcher
pin before the first dispatch. The directory binds case, tick, local
evidence, action and ordered route eligibility. The checked trust
document binds the pinned witness keys and authority information.
The existing policy and response parsers handle the admitted session.

| Recorded probe | Dispatches | Disposition |
| --- | ---: | --- |
| Candidate receiving the pinned startup and two signed attachments on the second route | 2 | Selected day 80 under the deliberately fixed proof premise. |
| Schedule broadcast receiving a newer governing receipt on the third route | 4 | Selected day 81. |
| Schedule broadcast receiving an unavailable response on that same eligible route | 4 | Abstained and retained the third attempted route in its unavailable list. |
| Broker-supplied change to third route reachability | 0 | Exit 2, directory pin mismatch. |
| Broker-supplied change to trust bytes | 0 | Exit 2, trust pin mismatch. |
| Broker-supplied arm override | 0 | Exit 2, invalid start frame. |

The first two rows deliberately keep the witness proof fixed while
injecting a newer receipt behind an uncontacted route. They probe response
isolation and differing dispatches. The differing sources are outside the
truthful signed snapshot premise and do not establish source accuracy.
The launcher pins in the [process transcript](first.json) were generated
from local development inputs. Independent custody must still fix the
arm, roster and trust through its own controlled launcher. Witness
enrollment, authenticated accounting and both empirical studies remain
open.

## Reproduce

Use the macOS sandbox profile, Rust and Cargo 1.95.0, and Python 3.

```sh
study=docs/research/development/h1-pinned-session
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
sh docs/research/development/h1-stream/replay.sh "$out" --macos-sandbox
cmp "$out/first.json" docs/research/development/h1-stream/first.json
PYTHONDONTWRITEBYTECODE=1 timeout 30 python3 "$study/probe.py" \
  "$out/rust-target/debug/agentcottage-research" > "$out/pinned.json"
cmp "$out/pinned.json" "$study/first.json"
```

The clean archive passed 37 R2, 18 M2 rehearsal and 20 H3 intake
tests, format, and strict locked offline Clippy. Both the older
process replay and the pinned replay reproduced the recorded bytes.
[Red test](red.log) · [Verification transcript](verification.log)

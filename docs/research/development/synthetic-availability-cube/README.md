# Single-relay proof availability sensitivity

Development evidence only · 2026-12-07 · [Pinned replay contract](PLAN.md)

The supplied snapshot's `routing.py` SHA-256 is `2097a57dd8812ee46c89c04dedc04467a586ead91a3e2ee2c508db83f0ce4c34`. Its result SHA-256 is `509ed9858284b942c3e0c6f8395e5d64d9055d3b23f2fab2e6ab52dab8533e1b`. The [retained supplied files](supplied-snapshot/) are distinct from the active Python model pinned at `cc287931594e1c33c1caa2d9cfd7ec064b6ea06c`. The active version extracts the route eligibility filter into a helper. Its fixture generator additionally contains the earlier H3 helpers. The frozen input and oracle files match byte-for-byte across both versions.

Every one of the 192 source decisions per implementation matched both the frozen oracle and schedule broadcast. Running the supplied and active implementations separately reproduced identical aggregates and identical case-level decision traces. The four bits reflect the existing closure root order with widths `[3, 3, 4, 4]`. Each row reuses the same 12 roots and has a 26-contact broadcast denominator. [Supplied result](supplied-snapshot/availability-cube.json) · [Active case decisions](evidence/active/decision-trace.json) · [Commands, model pins and replay hashes](evidence/verification.json)

| Proof pattern passing the cap | Candidate contacts | Additional charged contact headroom |
| --- | ---: | ---: |
| `1111`, all four proofs present | 16 | 2 |
| `0111`, first three-route proof absent | 18 | 0 |
| `1011`, second three-route proof absent | 18 | 0 |

Each missing proof adds its route width minus one to the 16-contact complete case. A missing four-route proof therefore costs 19. Multiple omissions cost at least 20. Total proof loss costs all 26. The headroom is an integer budget calculation at the unchanged 18-contact cap. A new attributable issuance, refresh or relay acquisition would use that headroom. [Scope-labeled combination figure](evidence/H1-Proof-Availability-Cube.png)

The replay contract was pinned at `7bc9ba5971462cebe280fa8e077dce4161fd894c` after receipt of the supplied results. The exact replay code at `0f2497630ec5ca0bf610a07f651118dbf9579d48` passed all three tests from a clean archive and retained the initial red outputs. Python 3.12.4 performed both replays. Matplotlib 3.10.8 reproduced the PNG byte-for-byte. [Red tests](evidence/red.log) · [Green tests](evidence/green.log)

This comparison covers fixed synthetic conditions. The 16 patterns carry no frequency or independent-sample weights. The active fixture source and oracle, the signed two-relay development study, and the formal H1/H2 gates each retain their existing scope. [Canonical loss-tolerant protocol](../../H1-LOSS-TOLERANT-PROTOCOL.md)

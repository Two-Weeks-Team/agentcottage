# Native M2 run order and offline reconciliation

Project-internal review of runbook `aa65608db1d0cf4f9555a5027b1f3a995f4e25db` and its earlier ordering change `18f62168fc534d9b60717877734fb0788885f44a`. The independent [review plan](PLAN.md) is pinned at `de600dde89cce08aded596c64f77bc5496359253`. All nine source and evidence checksums verified. The production M2 wire, anchor and CLI source match previously reviewed `29d143f4e6366f77804136c772058381f34440b2` byte for byte. The version under review changes the runbook and rehearsal coverage. [Exact scope and locked test log](verification.log)

The updated operational order tests the route while the reservation is still unused. It resolves the outcome of that probe, then rechecks the same reservation and absence of a committed start on reconnection. The authorized fresh start has a 30-second receipt deadline and requires an active signed lease. After the single effect, the original start supports replay on the same receiver journal and a separate observer settles it. The successor's acceptance is recorded while the grant is still active. Only then does revocation advance the epoch. A consumed start in the original epoch receives an ordinary denial. A later request under the revoked epoch returns a distinct signed refusal. Historical start and successor receipts retain their committed bytes. This differs from the order in the original preregistration narrative, with the same prespecified outcomes and single effect. The protected preregistration stays frozen. The actual authorized run needs the exact corrected procedure bound to its operating record before execution. [Original preregistration](../../../PREREGISTRATION-V2.md#native-m2--one-allowlisted-documentation-effect)

## Delayed-processing control

The original focused one-effect sequence and all 19 locked offline M2 tests passed in the clean archive. The separate scratch-only test repeats the unavailable-origin probe and then explicitly submits the original preparation to the now-available local authority. This models a delayed request with real local journals and synthetic role keys. No receipt from a transport queue is used.

| Probe state | Origin journal | Recoverable start | Target |
| --- | --- | --- | --- |
| Immediately after the unavailable-origin response | Reserved | None | Before bytes |
| After explicitly processing the original request on the reachable authority | Held | Exact committed original | Before bytes |
| Later intended issue with the same preparation | Held, later issue denied | Same original | Before bytes |

Both runs produced the same state results with different ephemeral start digests. An unused pre-reconnection journal is consistent with later issuance. For an actual offline observation, keep the exact probe reference and evidence of non-delivery or terminal cancellation or expiry that prevents later delivery. After reconnecting, a committed start requires reconciliation of that original attempt before applying a receipt or continuing. The published `orca orchestration request-show` help describes mutation receipts. A `completed` mutation landed, `pending` leaves the result unresolved, and `absent` cannot prove that nothing happened. These statuses alone cannot certify terminal non-delivery to an enrolled recipient. The route's actual disposition is still due. [Fixture outcomes](first.json) · [Command help and registration checks](readiness.log)

The read-only Orca recheck at `2026-12-07T21:34:56Z` returned the registered kickoff head `1460755873575c1ef73734065f27cad6402078ad`, zero attached pilot agents and zero matching agents in the paired host inventory. These checks concern visible registration. Actual scope, actor enrollment, journals, authority separation, live offline and revocation probes, one effect and independent observation, and the successor's read and return receipt remain open.

## Reproduction

Use Rust/Cargo 1.95.0 and OpenSSH 10.5p1. From a clean temporary archive of `aa65608`, verify the supplied evidence and run the original suite before appending the [independent probe](delayed_probe.rs). The original `tests.rs` SHA-256 is `5b2e24dd4dbc6af647ca199b673c0ba02ad9bf2698aa23f1ed4f8bba8c28195c`. The [probe log](probe.log) records both test executions, the scratch-only checks and the exact recovered digests.

```sh
shasum -a 256 -c docs/research/evidence/m2-run-order/SHA256SUMS
timeout 65 cargo test --locked --offline --manifest-path docs/research/m2-rehearsal/Cargo.toml
printf '\n' >> docs/research/m2-rehearsal/src/tests.rs
cat "$independent_checkout/docs/research/evidence/independent/m2-native-run-order/delayed_probe.rs" >> docs/research/m2-rehearsal/src/tests.rs
timeout 55 cargo test --locked --offline --manifest-path docs/research/m2-rehearsal/Cargo.toml \
  --lib tests::review_reconnection_requires_a_fresh_unused_reservation_check -- --exact --nocapture
```

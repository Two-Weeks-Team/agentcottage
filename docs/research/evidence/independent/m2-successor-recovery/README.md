# Independent local M2 successor recovery review

This project-internal review covers the exact `m2-wire` successor CLI and enrolled origin journal. The prospective [review plan](PLAN.md) was pinned at `4bd3e96ab4429633fe2d3e96f8bb1fed9171397f`.

| Object | Commit or SHA-256 |
| --- | --- |
| Review base | `fc201b7a0756dc6f5de2735f411a22ad08c058ae` |
| Developer plan | `a45acb4d7837e552da1661b20eb7923e0871db36` |
| Candidate source | `29d143f4e6366f77804136c772058381f34440b2` |
| Developer evidence | `7887b2d3a211f9d46ff33a063109ba2d9f29b8ce` |
| Developer manifest | `eb8e658b6ef812f100e2ef3250dcaf2bd6c82a1ecba5c66367e97b53511dc61c` |
| Local arm64 release | `3d8616cb26972f8798c2131112909febce6a4033faddfc490f5a33fd5a52447a` |

## Results

The implementation commits the original signed handoff envelope and its accepted acknowledgement together with the payload references and pair hash. Historical recovery checks the enrolled origin journal, the exact settled observation and the signed chain of role, nonce, and payload references. It opens the existing database read-only. The new release path holds the origin transaction across the current grant epoch and active lease checks and the creation of the owner signature.

| Local observation | Result |
| --- | --- |
| Recover before the origin records successor acceptance | Exit 2 with empty stdout, including after the successor fixture has signed an acceptance. |
| Record the accepted receipt and resend the same acknowledgement | Exit 0. Recovery returns the original two envelopes without the excerpt. |
| Present an independently valid alternate timestamp on the same acknowledgement | Exit 0 on the preserved pre-record snapshot and exit 2 on the committed journal. The committed journal stays byte-identical. |
| Request a fresh release after revocation advances epoch 9 to 10 | Exit 2 with empty stdout. |
| Recover after revocation and deletion of the transfer, excerpt and four private fixture keys | Exit 0. The original signed pair matches byte for byte. The enrolled database hash and modification time stay fixed. |
| Recover from the receiver path or the enrolled origin path while its journal is absent | Exit 2 with empty stdout and no journal creation. |

The developer's existing suite includes one scoped change on a temporary fixture file followed by separately read-back and replay. The additional CLI test instead labels its observer statement as synthetic and leaves all target reads and writes outside its execution. That difference keeps the successful origin recovery result separate from actual observation and transport evidence. The test confirms that an already signed alternate can be valid as a first receipt. The origin's first commitment controls which signed acknowledgement it will retain.

A successor may already possess a release within its original lease. Origin revocation prevents new releases under the old epoch. The historical pair carries its original receipt times and cannot provide the recipient with an online revocation check. Where the recipient has signed but the origin has not recorded the acknowledgement, the origin's journal alone cannot recover that exact evidence. The live run needs original recipient retention and independent return-route evidence.

## Reproduction

All 15 developer manifest entries verified in the clean archive. The [verification log](verification.log) records 19 locked offline Rust tests, formatting, strict Clippy and the debug build. Two path-remapped release builds from separate source and build directories matched byte for byte and passed local strict signature verification. The fixture-only test extension ran twice with the identical debug executable and once with the byte-identical release executable. Independent fixture keys produce different receipt digests across runs, while the recovered and original pair match within each run. The first shell wrapper attempted to use a read-only zsh variable and stopped before invoking Cargo. The corrected invocation and exact candidate command results are retained. [Build comparison](release.log) · [Probe logs](probe.log) · [Machine-readable result](first.json)

Use a clean, temporary source archive of `29d143f4e6366f77804136c772058381f34440b2`. The installer verifies the original integration test's SHA-256 and changes only that copy of the test harness.

```sh
python3 -B "$independent_checkout/docs/research/evidence/independent/m2-successor-recovery/install_probe.py" docs/research/m2-rehearsal/tests/anchor.rs
timeout 55 cargo test --locked --offline --manifest-path docs/research/m2-rehearsal/Cargo.toml --test anchor review_successor_recovery_cli -- --exact --nocapture
```

The authorized two-Mac transfer, enrolled executor, independent observer and successor, signed journal pair, actual one-effect read-back, real offline and stale-grant refusals and recipient receipt return remain open under the [paired-pilot prerequisites](../../../2026-12-07-LIVE-GATE-CHECKPOINT.md#inputs-that-allow-resumption).

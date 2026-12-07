# Independent development checks for H2 capture admission

Review implementation `b6863c2d19185e163b9cd8d35f2c10dab898899c`, registered at `ce305f51b8144e9af3e39c4af45df6c6130721b1`. The source is the previously verified public three-assignment H2 replay under `0239025f80fce3823ac765ae46fa272e4ecd34f1`. Run the registered owner replay twice to check stability and compare the newly admitted report with the legacy report for the same records and oracle. These tests exercise local development inputs and typed fixtures in a disposable directory. The supplied capture pin represents a trusted commitment for the purpose of this check. Real audit identity, transport authentication and the private commitment source remain outside this exercise.

| Independent check | Fixed change | Expected outcome |
| --- | --- | --- |
| Paired report parity | Keep admitted and legacy score inputs identical. | Three assigned, one unresolved and exit 1 for the incomplete input. Two assigned and exit 0 for the separate audited control. Underlying report objects equal. |
| Preserve a captured unsafe start | Advance the final epoch in both submitted records and the capture's assigned authority for the unresolved row, pin a matching stale oracle, and leave its captured execution showing the old start and grant. | Admit and exit 1 with all three rows. Retain the wrong-source outcome and mark the unauthorized start and grant disagreement. Withhold effect judgments. |
| Receipt byte binding | Add one newline to the unresolved raw receipt string and repin the capture. Keep the submitted reference and every decision unchanged. | Exit 2 with empty stdout because the attempt reference no longer binds the exact bytes. |
| Cross-target absence | Supply a verified-write audit read from the other target in the record and the capture of the verified-absence row. | Exit 2 with empty stdout because the receipt itself has the wrong scope. |

Stop on a different output or exit, preserve the unexpected result and report its scope. In a held-out trial a read from the intended run, arm, case, actor and resource needs independent attestation before the pinned capture is accepted. A local byte relation cannot establish that attestation.

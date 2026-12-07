# M2 signed journal enrollment

The live `m2-wire` commands open SQLite at the two role paths signed in the run anchor. The origin and receiver enroll their separate canonical paths before the four [anchor signatures](M2-RUN-ANCHOR.md) are collected. The current CLI checks the required path against the signed role before opening either journal. A journal supplied in place of the enrolled origin or receiver fails before SQLite opens it. A path through a symlinked parent fails if its physical path differs from the signed spelling on that host.

## Enrollment and recovery

Add `journals` to the signed `anchor.json`. It contains exactly `origin` and `receiver`, each a distinct absolute file path outside the pilot checkout. Use the physical parent directory on the respective host, including its canonical spelling. The owner and executor establish the two hosts and separately controlled directories under the existing approval. Keep exact paths and local custody records private. The signed manifest digest also binds the journal paths in preparation, start, effect read-back and handoff receipts.

Use the enrolled paths with the [wire workflow](M2-WIRE-RECEIPTS.md) and [revocation probe](M2-REVOCATION-EVIDENCE.md). Preserve the same files, signed anchor and receiver nonce across restarts. A missing, replaced or restored journal interrupts the pilot. Establish custody and inspect the actual file and receipts before taking any further action. The command checks the path and the persistent journal's stored state. The enrolled actors still control the directory, preserve the file and verify the actual machine and route. A path is insufficient to establish those facts.

Earlier bundles without journal paths remain readable by the anchor verifier and signed historical refusal verifier. The new CLI requires the signed paths for any operation that opens a journal. Prior fixture evidence remains verifiable at its original exact head.

## Receiver toolchain preflight

The existing Mac mini shell reported `arm64`, OpenSSH 10.5p1 and selected developer tools. Cargo and Rustc were absent from that shell's command path. The clean local build of `m2-wire` is an arm64 Mach-O executable with macOS 11.0 as its declared minimum and system library dependencies. The local signature check passed. Use the existing authorized route to transfer the pinned binary into the receiver's scoped private staging location once enrollment is established. Verify its SHA-256 on receipt and capture a receiver-side execution check before using it in the pilot. Transfer and receiver execution remain pending. [Toolchain transcript](evidence/m2-journals/toolchain.log)

The newer [release preflight](development/m2-release-preflight/README.md)
pins both executables after the request-bound authority review. It
records byte-identical local releases, release-mode tests, and the
paired shell's fresh read-only baseline output. Recipient-side
binary receipt and startup still require the enrolled route.

## Scope of the development check

At the preceding head, the same signed fixture preparation reserved and issued a start in two separate temporary origin files. The new fixture allows issuance only at its enrolled origin. An alternate path and the receiver path are refused, and restart recovers the original start. No target read or write ran in either fixture probe. Actual host and actor enrollment, the paired effect, independent observation and handoff remain open. [Verification log](evidence/m2-journals/verification.log)

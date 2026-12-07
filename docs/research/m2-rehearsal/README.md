# Local M2 rehearsal v0.1.0

The rehearsal uses two durable SQLite files and a temporary local `README.md` to exercise the mutation and receipt boundary in the [native plan](../M2-PREFLIGHT.md). Test cases check missing acknowledgment, an uncertain post-write restart, repeat protection, the supplied offline condition, the committed revocation cutoff, changed intent and target bytes, and an incompatible observer identity. The tests remove the temporary directories on completion. They use the same locked SQLite, SHA-256 and temporary-file dependency versions as the R0 archive.

```sh
cargo fmt --manifest-path docs/research/m2-rehearsal/Cargo.toml -- --check
cargo clippy --manifest-path docs/research/m2-rehearsal/Cargo.toml --locked --offline --all-targets -- -D warnings
cargo test --manifest-path docs/research/m2-rehearsal/Cargo.toml --locked --offline
```

This library is used by the local test harness. Its caller-supplied observer identity and availability are fixture inputs. Real Orca role enrollment, authenticated wire receipts, isolated transport-offline injection and independent Mac mini observation are prerequisites for live use. The M2 acceptance matrix uses the fixture evidence only for local implementation checks. [Recorded results](../evidence/v2/m2-rehearsal.log)

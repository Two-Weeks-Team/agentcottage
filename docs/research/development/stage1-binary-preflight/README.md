# Stage 1 local executable preflight

2026-12-08 · Candidate-owned release and historical comparison executable

The [methods-only registration](../../2026-12-08-METHODS-ANCHOR-REGISTRATION.md)
has its existing evidence cutoff. This local package pins
the candidate-owned executable and recovers the historical R2.1 executable.
The proposed four-arm study still requires the independently authorized
comparator and its frozen executable and adapter, complete assembly and
custody. No new primary cases are present in the preparation package.

| Executable | Exact source and role |
| --- | --- |
| `r2-stage1` | `53b760f3e5d7f51d81c54115fe381cb285f4baa3`, Rust tree `57bd49ca8b31cee00f67a0054cf00c3916925ce8`. Candidate inquiry and qualification/scoring are distinct commands in the same Rust binary. |
| `r21-frozen` | `4a54d16c42006f2ffdcbcfb36e419efa0b325f38`. Project-signed tag object `c5bff0b55be6e37261740082b231c78c7b152300` covers the locked historical executable for the frozen selective and schedule broadcast policies. |

Two clean arm64 release builds of the candidate produced the same
3,886,752 bytes and passed local code signature verification. All 80
R2 tests passed in release mode, and the rebuilt historical executable
matched its existing signed digest. [Both executable hashes](BINARIES.sha256)

The same candidate digest replayed the earlier exact public archives.
The comparator declaration controls retained 98 attempts and 48 effect
assignments, with zero primary profiles qualified. The H1 public loss
cross retained all three role shards and its original contact and
source accounting. The H2 public canonical and attribution-isolation
results retained the 192 assignments, exact effect and confirmation
controls, the unresolved case and the proven unauthorized case. Those
replays match the earlier archive bytes. They qualify executable
reproduction on the recorded toolchain within the disclosed examples.
[Command results and source pins](verification.log)

The full freeze still needs the independent operator and launch
observer, their authorized executable and adapter, equivalent verified
rights and history, complete operating cost and response capture, and
the sealed inputs and oracle in separate custody. The H1/H2 empirical
verdicts and native M2 and real H3 gates are preserved.

## Reproduce

Start from the exact preflight evidence revision listed in PR #51. The
script verifies its manifest, including the local `GOAL.md`, before it
exports any source. The checkout also needs the named candidate,
historical evidence objects and signed R2.1 tag in its Git database.
Use arm64 macOS 27.2, SDK 27.2, Rust and Cargo 1.95.0 and Python 3.12.4
with cryptography 48.0.0. The recipe uses a new private scratch workspace
and runs the existing public fixture runners from their own Git archives.

```sh
sh docs/research/development/stage1-binary-preflight/reproduce.sh
```

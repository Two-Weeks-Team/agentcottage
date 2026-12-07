# Independently observed H1 transport coverage

Development evidence · 2026-12-08

The [prospective plan](PLAN.md) was committed at `ada8afc`. Public
controls were frozen at `a15860b`. The implementation reviewed here
is `137fe8700295c20bf3e1a634105e3d772423725d`, based on the reviewed
[authenticated cost intake](../h1-cost-run-binding/STOP-BOUNDARY.md)
at `1f70bdf387e8cecd0b3d52c191750a3c7ad69ff2`.

The added development entry point checks a separately pinned observer
identity and key, and closed route and registry records. Each signed
stream binds the exact coverage scope and pre-run cost roster. The
observer's signed observations stay byte-identical when the submitted
cost ledger changes. The verifier checks stream windows, order, closure,
raw requests and nonce uniqueness. It reconciles run, exact request
digest and terminal transport disposition before invoking the crossed
scorer on the already verified inputs.

| Public control | Observed result |
| --- | --- |
| Matching ledger and streams | 96 independently attested fixture attempts and one pre-send cancellation. The cancellation contributed zero. The candidate cost was 18 against the fixed 26-contact schedule arm in the supplied cell. |
| Acquisition timeout and retry jointly removed from the launcher, meter and submitted ledger | The earlier entry point reported candidate cost 16. The covered path retained 96 confirmed fixture attempts, including the two independently recorded attempts, and withheld the comparative report. Both paths received the same reduced cost bundle. The covered cases used the same signed observer bytes. |
| Independent charge with an unassigned run | 97 observed fixture attempts. The unassigned attempt remained in the coverage report and the paired report was withheld. |
| Submitted ledger entry absent from the observer stream | 95 confirmed attempts and one ledger-only issue. The paired report was withheld. |
| Unresolved dispatch boundary or mismatched outcome | The known 96 observed attempts remained visible and the paired report was withheld. |
| Independently signed closed, empty registry stream | The scoped verifier admitted 94 observed attempts on the declared fixture inputs. This control demonstrates dependence on the independent observer's conformance to the capture boundary. |
| Invalid observation evidence | Eight controls exited 2 with empty stdout. They exercised a missing stream, timestamp outside the window, second use of a nonce, sequence gap, shared role, actor alone, key alone and unauthorized signature. |

The full first output and replay preserve the signed synthetic inputs,
including the disputed costs and refusal records. [Raw fixture archive](first.tar.gz) ·
[Summary](summary.json) · [Legacy first observation](red.log) · [Verification](verification.log)

The development observer uses a separate fixture key, with normalized
dispositions generated from known public requests. Actual route
exclusivity, field observation, transport start and stop receipts,
reservation reconciliation and trial-wide nonce custody remain open.
An independently operated comparator and fresh sealed case custody are
required for the next comparative readout. M2 and H3 still require their
empirical runs.

## Reproduce

Use Rust and Cargo 1.95.0 and Python with cryptography 48.0.0 from the
exact evidence commit. Each command invokes a bounded public replay.

```sh
study=docs/research/development/h1-transport-coverage
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 50 python3 -B "$study/replay.py" "$out/target/debug/agentcottage-research" "$out/replayed"
diff -qr "$out/reference" "$out/replayed"
```

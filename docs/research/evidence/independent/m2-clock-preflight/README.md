# M2 paired clock and checkout preflight review

Project-internal review of `aee851c8e3a3714a056a48d5325200a960f596fc` against `7c82ee4c313e171de304106349319daba9c795f8`. The [criteria](PLAN.md) were frozen at `af9eb5e9073ec0e7464b2d94d6f3bf003e978761`. All five manifest entries verified against `abfcd193bf79f2f96dfc319256dd82bd4e07805c4f737e2516e9544ce66f52ca`. The M2 implementation still matches released source `5a2a4e7c2dd55adeadb7509e448021c6923f308b` exactly. The reported whole-checkout Git status is clean for tracked and ordinary untracked paths at the sample, and the reported HEAD matches the pinned kickoff checkout `1460755873575c1ef73734065f27cad6402078ad`. This review uses the author's sanitized observation and registered checkout records. The raw paired transcripts stay in their existing custody, including the excluded incomplete command.

| Quantity | Independently recomputed |
| --- | ---: |
| Origin wall-clock bracket width | 1.446935000 s |
| Origin monotonic observation duration | 1.446929542 s |
| Wall width minus monotonic duration | 5,458 ns |
| Conservative Mac mini minus origin offset at the recorded sample | −0.490202000 s to +1.956733000 s |
| Width of the derived offset interval | 2.446935000 s |

The receiver's integer second defines a one-second quantization cell. Subtract the latest origin reading from the start of that cell for the lower limit, and the earliest origin reading from the end of the cell for the conservative upper limit. This assumes the origin wall clock brackets the sampling instant. Agreement of aggregate wall and monotonic durations is a consistency observation. Clock behavior after the sample still requires verification. The observation also includes setup-shell command processing and readback. Active start-route delivery and the receiver deadline remain separate measurements. [Recorded and calculated quantities](first.json)

![Conservative M2 clock offset interval from one summarized setup observation](paired-clock.png)

The figure is calculated from the retained timestamp summary. The plotted origin endpoints, half-open receiver quantization cell, offset endpoints and units were checked visually. Both PNG renders matched byte for byte. [Rendering transcript](figure.log)

## Request and receipt timing

The pinned code compares both the request issue timestamp and a received receipt's issue timestamp with the checking host's integer wall clock. With stable clocks and hypothetical 25 ms delivery, the observed interval allows a receiver-ahead example that would trip the origin's future-request guard. A receiver-behind example can trip the receiver's future-receipt guard. With aligned clocks the same examples pass those particular checks. For an uncapped 30-second request on a stable receiver clock, signing on a whole-second timestamp leaves strictly more than 29 and at most 30 real seconds before expiry, depending on the signing fraction. An earlier lease deadline can shorten the window. These controls do not estimate actual M2 latency or establish an operating clock tolerance.

The independent scratch Rust test used a correctly signed executor request with an issue time set ten seconds ahead in the fixture. It was refused with the reservation unused, no recoverable start and zero target effects. A newly signed current request issued a start on the same reservation and recovered the exact bytes. The focused test passed once in the exact archive, with 18 other library tests filtered. [Exact test output](probe.log) · [Prior expiry and held-state review](../m2-expiring-request/README.md)

The paired clock and checkout sample supports preparation. Current role and journal enrollment, clock and checkout verification within the run, receiver binary startup, terminal offline disposition, typed start, actual effect, independent observer and successor remain open. The 30-second signed limit and previously scoped single append are preserved.

## Reproduce

Use the adjacent repository with the exact author commits, Rust/Cargo 1.95.0, Python 3.12.4 and Matplotlib 3.10.8. Set `python` to the interpreter with Matplotlib. The arithmetic and both render comparisons exited 0. The scratch-only probe exited 0.

```sh
set -eu
review="$PWD/docs/research/evidence/independent/m2-clock-preflight"
author=$(cd ../hypothesis-validation && pwd -P)
scratch=$(mktemp -d)
for copy in first repeat; do
  python3 -B "$review/check_preflight.py" "$author" > "$scratch/$copy.json"
  MPLCONFIGDIR="$scratch/mpl" timeout 30 "$python" -B "$review/render.py" "$scratch/$copy.json" "$scratch/$copy.png"
done
cmp "$scratch/first.json" "$scratch/repeat.json"
cmp "$scratch/first.json" "$review/first.json"
cmp "$scratch/first.png" "$scratch/repeat.png"
cmp "$scratch/first.png" "$review/paired-clock.png"
git -C "$author" archive 5a2a4e7c2dd55adeadb7509e448021c6923f308b -- docs/research/m2-rehearsal > "$scratch/input.tar"
tar -xf "$scratch/input.tar" -C "$scratch"
cd "$scratch"
source=docs/research/m2-rehearsal/src/tests.rs
printf '%s  %s\n' 19eaae23e66791c8956d0dcd58a5d562e074680c22c33fbd4a4974e6d733e451 "$source" | shasum -a 256 -c
printf '\n' >> "$source"
cat "$review/future_request.rs" >> "$source"
timeout 50 cargo test --locked --offline --manifest-path docs/research/m2-rehearsal/Cargo.toml \
  --target-dir "$scratch/target" --lib tests::review_clock_ahead_request_leaves_reserved_authority_untouched -- --exact --nocapture
```

# M2 paired clock and checkout preflight

2026-12-08 07:21:47 KST · MacMiniHome · Registered `native-validation-pilot`

The existing Orca read-only setup terminal confirmed it was running at the
physical path in the [registered worktree evidence](../../evidence/m2-anchor/orca-worktree.json).
It returned kickoff HEAD `1460755873575c1ef73734065f27cad6402078ad` and an
empty Git status across the checkout, including ordinary untracked files. The
[earlier paired release preflight](../m2-release-preflight/README.md)
established the exact README digest and path status.

The Mac mini sampled its Unix clock at integer second `1796682107`.
The origin wall clock bracketed that sample between
`1796682106.043267000` and `1796682107.490202000`.
Accounting for the remote second's quantization, the conservative
Mac-mini-minus-origin offset bounds at the sample were **−0.490202000 s to
+1.956733000 s**. The origin's monotonic duration was 1.446929542 s.
This is one paired setup observation. Recheck the clocks and current
checkout before the signed run. Enrolled route delivery and application
within the 30-second request deadline remain open.

## Observed sequence

1. `orca terminal list --environment MacMiniHome --worktree name:native-validation-pilot --limit 20 --json` exited 0. The complete inventory had one connected, writable terminal titled `AgentCottage native read-only preflight` at the pinned worktree path. In the first attempt the local validator treated the returned cursor as an integer and exited 1 before sending any remote input. The cursor was a decimal string.
2. With the cursor accepted as an opaque value, `orca terminal send --environment MacMiniHome --terminal <setup handle> --text <read-only command> --enter --json` returned acceptance. `orca terminal read --environment MacMiniHome --terminal <setup handle> --cursor <saved cursor> --limit 90 --json` showed the clock line and the remote error `zsh: read-only variable: status`. The local verifier exited 1 because it had no checkout result. That sample was excluded from the offset calculation.
3. The corrected read-only command used the distinct variable `m2_worktree_status`. Using the same terminal with a fresh cursor, send, stream read, and `orca orchestration request-show --environment MacMiniHome --request <send request ID> --json` each exited 0. The receipt lookup reported `terminal.send` in state `completed`. The separate cursor read contained exactly one marked time and one marked checkout result.

The corrected command checked that `/bin/pwd -P` matched the pinned
physical path, ran `/bin/date -u +%s` and read Git with
`GIT_OPTIONAL_LOCKS=0`. It used `git rev-parse HEAD` and
`git status --porcelain=v1 --untracked-files=normal` and emitted
`checkout=clean` only when the latter returned empty output. The clock
bracket starts immediately before sending input and ends when the complete
marked output arrives. It includes the shell and readback. The offset
limits are the remote second's start minus the origin upper bound and
the remote second's end minus the origin lower bound. The origin wall
and monotonic durations differed by less than 50 ms.

## Reproduce the recorded calculation

From the repository root at this evidence revision.

```sh
set -eu
shasum -a 256 -c docs/research/development/m2-clock-preflight/SHA256SUMS
python3 - <<'PY'
import json
from pathlib import Path

record = json.loads(Path(
    "docs/research/development/m2-clock-preflight/observation.json"
).read_text())
origin_start = record["origin_lower_unix_ns"]
origin_end = record["origin_upper_unix_ns"]
remote_second = record["remote_unix_second"]
ns_per_s = 1_000_000_000
bounds = [remote_second * ns_per_s - origin_end,
          (remote_second + 1) * ns_per_s - origin_start]
anchor = json.loads(Path("docs/research/evidence/m2-anchor/orca-worktree.json").read_text())
assert bounds == record["remote_minus_origin_offset_bound_ns"]
assert abs(origin_end - origin_start - record["observation_ns"]) < 50_000_000
assert record["paired_head"] == anchor["head"]
assert record["whole_checkout"] == "clean"
print("Offset bounds in nanoseconds", bounds)
PY
```

The [sanitized observation](observation.json) retains digests of the
private cursor, send, readback and lookup responses. The first incomplete
command's send and readback digests are respectively
`8e4c3373dbce9360460f9b15102681d67d5e1e90a1505735291b45aba4cd734f`
and `f97224fb43dbd2bfec65702b329b50afc311a3c57fffdb3e5b56312b24235571`.
Raw records remain in restricted local custody. No operator acted in an
enrolled pilot role. The signed start, README effect, independent observer,
offline probe and successor receipts remain empirical endpoints.

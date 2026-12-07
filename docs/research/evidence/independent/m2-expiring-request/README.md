# M2 request expiry and refusal scope

Project-internal review of local development head `eb3b7b0e65c5ef9b061bc54e6e0b38c841cf464e` against `d9a238da8c8a3dfcdc5e373917fd7d701abfdd10`. The [independent plan](PLAN.md) is pinned at `83f044f278dcdb2d725d485f97ed22625260ee8e`. All 15 developer manifest entries verified against manifest SHA-256 `ecdc5ddfc71499867594f8770dceaf31e8d661c3b4ad4f40050a3a697fd228e8`. The clean archive passed 21 locked offline Rust tests, formatting and strict Clippy. The independent test module was appended only in a scratch archive. All three new tests and the resulting combined 24 tests passed. [Clean build log](verification.log) · [Independent test log](probes.log) · [Combined log](combined.log)

| Disposable control | Observed disposition |
| --- | --- |
| The request is live when it reaches a busy `BEGIN IMMEDIATE`, then expires before the origin writer lock is released | The expiry error leaves the reservation unused and no start recoverable. A fresh request can issue exactly once. The target stays at baseline. |
| The origin issues while the request is live, but the target first receives the start after that deadline | The receiver denies the first effect. The origin stays held. The original receipt is recovered byte for byte and a new request fails to issue a second start. The target stays at baseline. |
| Two distinct fresh executor requests against one revoked preparation | Both receive owner-signed refusals that verify the original preparation and revoked epoch. The refusals bind neither the request digest nor its unique identifier. Both leave the target unchanged with no start. |

The expiry fence addresses the earlier delayed-processing witness locally. The receiver and origin use the enrolled wall clock for their time checks. Actual clock agreement and the exact offline probe's transport disposition still need separately observed evidence. A first delivery after expiry of an already issued start leaves the run held with zero effects. Record the outcome and reconcile the exact original receipt before considering any further action. Under the committed one-start plan a replacement issuance is denied. [Prior delayed-processing review](../m2-native-run-order/README.md) · [Retained structured outcomes](first.jsonl)

**Important evidence limitation.** `issue-request` binds an issued start to the executor request digest. Its post-revocation refusal signs the preparation digest, the requested and current epochs, and the refusal time. `verify-revocation-denial` takes the preparation and denial only. An independent reviewer cannot identify which of the two distinct requests a signed refusal answered from those bytes. For an exact-request claim, retain authenticated transport evidence binding the literal request and the returned refusal. If that linkage is unavailable, the signed receipt supports the preparation's epoch denial and the exact-request endpoint remains open. This finding concerns attribution; both requests were refused without starts or effects.

The runbook's enrolled identities, journal paths, actual isolated Orca route, terminal transport event, real target effect, direct independent read-back and successor acceptance and return remain open. No paired host, author worktree, remote issue or PR, shared draft, actor registration or sealed custody was modified.

## Exact reproduction

Use Rust and Cargo 1.95.0 on the local host. The recipe retains the exact source archive before appending the probes. The focused and combined outputs each reproduced the retained JSON lines byte for byte. [Traced reproduction](replay.log)

```sh
review=docs/research/evidence/independent/m2-expiring-request
author=$(cd ../hypothesis-validation && pwd -P)
scratch=$(mktemp -d)
bash -x "$review/replay.sh" "$author" "$scratch"
```

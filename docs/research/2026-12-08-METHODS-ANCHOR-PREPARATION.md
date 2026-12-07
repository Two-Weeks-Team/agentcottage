# Private Stage 1 methods anchor preparation

Preparation record · 2026-12-08

The reviewed local methods package is
`a0ca02fdcaf274277d54508500d200b0192dc743`. The coordinator
verified its seven source pins and the historical R2.1 baseline.
The reviewed design fixes 144 profiles, including 99 primary and 45
stress profiles, with twelve budget roots and 26 broadcast contacts.
Before scoring a fresh holdout, the full freeze also requires an
independent comparator, authenticated capture and custody.

| Object | Verified value |
| --- | --- |
| Snapshot parent | `1460755873575c1ef73734065f27cad6402078ad` |
| Scoped snapshot commit | `d54d8a9736b106cf8db53d9ca88387e7996ff225` |
| Proposed private ref | `refs/heads/ComBba/agentcottage-stage1-methods-v0.11` |
| Snapshot manifest SHA-256 | `c6e79ab510922102594b23ced4c58828d6d9209cd920f7dd7615891eef9a36f7` |
| Package scope | Twelve added documentation and manifest files. Eleven file digests checked. |

The local snapshot uses the verified kickoff as its parent and copies
the exact reviewed method documents and package. The original source
commitments and null anchor fields remain in the prepared payload.
The snapshot archive matches all seven source pins, both package
entries and all eleven scoped snapshot digests.

The private repository returns no matching remote branch. The
authenticated command
`gh api -i repos/Two-Weeks-Team/agentcottage/commits/d54d8a9736b106cf8db53d9ca88387e7996ff225`
exited 1 with HTTP 422 at server time 2026-12-07 16:09:31 UTC. That
response is a preflight absence check. Its full private response
SHA-256 is `e580b81afb50473f3549453f3eee3cf6d7c06d3d3ee0296c4c38078461cd90a5`.

The exact private reference needs coordinator authorization. After
registration, retain the authenticated response and independent
observation that identifies the exact remote object. The historical
R2.1 tag signature verified with its allowed-signers file. No
repository signing key was configured and the local SSH agent
reported no identities during preparation. The proposed registration
uses an authenticated private server receipt. Its signature scope
is subject to the approved anchoring route.

## Verify the scoped snapshot

```sh
out=$(mktemp -d)
git archive d54d8a9736b106cf8db53d9ca88387e7996ff225 | tar -xf - -C "$out"
(
  cd "$out"
  shasum -a 256 -c docs/research/methods-commitment/SNAPSHOT-SHA256SUMS
)
```

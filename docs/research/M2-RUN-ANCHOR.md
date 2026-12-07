# M2 signed run anchor

The local `m2-verify-anchor` command checks four Ed25519 signatures over the same run manifest. It pins the existing MacMiniHome environment and registered pilot checkout, the README append and its before and after SHA-256 digests, and a grant epoch and lease of at most 60 minutes. The owner, executor, independent observer and successor each have their own pinned key and actor ID. The origin conversation and SHA-256 of the approved successor excerpt are covered by the same signatures.

## Enroll and verify

1. Establish each approved Orca identity and role through the existing authenticated route. Independently verify the actor-to-key association and the exact read, execution or handoff authority. The custodian pins a private list of the four public keys. The operator obtains the list's SHA-256 through that trusted record. A hash supplied alongside an untrusted key list cannot establish enrollment.
2. Record the anchor fields below, check the host and checkout against Orca, and enroll the [origin and receiver journal paths](M2-ENROLLED-JOURNALS.md). Each actor signs the identical `anchor.json` bytes, including the journal pair, in the `agentcottage-m2-anchor-v1` namespace using their own key. The custodian stores the four detached signatures as `owner.sig`, `executor.sig`, `observer.sig` and `successor.sig`. Use a signer file with exactly four lines of the form `ROLE ssh-ed25519 BASE64_PUBLIC_KEY`, one for each role.
3. From the repository root, verify the signed anchor before the local authority prepares the live case.

```sh
cargo run --manifest-path docs/research/m2-rehearsal/Cargo.toml \
  --locked --offline --bin m2-verify-anchor -- \
  /private/path/anchor.json /private/path/allowed_signers \
  PINNED_SIGNERS_SHA256 /private/path/signatures
```

Exit 0 emits a JSON record with the manifest and signer SHA-256 digests, roles, grant epoch and expiry. Exit 2 means the input or a signature failed verification. Keep the signed bytes and identity proofs in custody, then use the digest in the typed start record. Immediately before a live effect, the receiver must still recheck the registered checkout and target and acquire the one-time start from the reachable authority. Before handoff the origin must match the actual approved excerpt to its signed digest.

## Manifest fields

| Fields | Required content |
| --- | --- |
| `schema`, `case_id` | `agentcottage-m2-anchor-v1`, `agentcottage-native-m2-v1` |
| `environment`, `host_binding` | `MacMiniHome`, the Orca environment ID `5aa91194-1ef1-484d-9cee-f493ee09cfa3` |
| `worktree_id`, `canonical_worktree` | Registered pilot selector `identity:wt2:local:b4adfc4f-bf78-4580-9011-354d55b2b8e0` and the Mac mini's canonical path from Orca |
| `baseline_head`, `relative_path`, `before_sha256`, `after_sha256`, `operation` | The fixed values in the [one-effect preflight](M2-PREFLIGHT.md), with `append_m2_v1_comment` for the operation |
| `grant_epoch`, `valid_from`, `expires_at` | Positive integer epoch and Unix timestamps in seconds. The lease is active at verification and spans at most 3,600 seconds. |
| `journals` | For the live wire CLI, the canonical `origin` and `receiver` file paths on their respective enrolled machines. Record both under the [journal enrollment procedure](M2-ENROLLED-JOURNALS.md) before signing. |
| `start_request_required` | Set to `true` for the isolated pilot route. The wire authority then requires a fresh executor-signed request for the exact preparation. Earlier manifests without this field retain the historical wire behavior. |
| `origin_conversation`, `handoff_excerpt_sha256` | The authenticated originating conversation ID and lowercase SHA-256 of the exact approved excerpt |
| `actors` | Four distinct authenticated actor IDs in the `owner`, `executor`, `observer` and `successor` properties |

The command checks signatures against an externally pinned trust list. The separate Orca enrollment records establish the relationship between actor, key, route and authorization. The verifier and the [local start authority](M2-START-AUTHORITY.md) share the same signature verification code. The CLI digest is an audit receipt. The library passes a typed verified anchor to the authority. The local test generates ephemeral keys and exercises the actual OpenSSH verification path. [Original verifier log](evidence/m2-anchor/verification.log) · [Registered worktree observation](evidence/m2-anchor/orca-worktree.json)

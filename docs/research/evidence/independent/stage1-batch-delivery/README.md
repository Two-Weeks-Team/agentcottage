# Independent two-arm batch-delivery review

Review head `2752c270d7c6cc0920a8097210899f90c236bed6` against `cc5ac80a5c2c7802883b4f868ff99c23e2878a6a` and evidence head `2001e868877f9f6b8f4b4ea41c6a7dbc07a40e8b`. The primary archive SHA-256 is `fa87ce3faf766426b0e34bb792cbdb490b82467f7b89706459cde027f01c4d8e` and its published manifest SHA-256 is `5848bcfbfdef6ed1e5200dbd95fe0042d856466489e34be67cc82c7c4355f6b2`. The Rust implementation is unchanged over the scoped source delta. A clean archive passed all 80 locked offline Rust tests and verified the 47 supplied manifest entries. All three bounded witness-role replays matched the retained archive byte for byte. [Prespecified independent checks](PLAN.md) · [Exact commands and exits](verification.log)

## Observed local development profiles

The independent checker read all 146 preparation and 3,504 inquiry transcripts for 1,752 paired case decisions. It reconstructed the source and inquiry grant outcomes from the frozen oracle, checked both arms' literal startup parity and matching reached responses, and verified the archived Ed25519 fixture roles against the correct scope. All profiles retain 12/12 exact candidate sources and 26 broadcast inquiries. The source-only comparison contains no executed action. [Machine-readable independent results](first.json) · [Exact pinned replay](exact.log)

| Delivery mode | Charged candidate contacts | Profiles passing the 30% budget |
| --- | ---: | ---: |
| Proof through reached routes | 17–21 | 15/48 |
| Proof preloaded for two fixed cases | 15–17 | 48/48 |
| Proof preloaded for all four cases | 13 | 48/48 |
| Foreign proof preloaded | 21 | 0/1 |
| Paid batch with no delivered proof | 27 | 0/1 |

All counts include the recorded candidate-paid batch call for each profile. Among the 33 route-only profiles with at most two missing first attachments, 15 pass and 18 fail. With exactly two missing first attachments each route-only profile costs 19. The illustrated profile curves show the maximum count by loss cardinality and the range across placements. The dashed 30% reference is 18.2, with a largest passing integer of 18. [Reproduced PNG](h1-batch-delivery.png) · [Verified visual and source review](FIGURE-REVIEW.json) · [Image manifest](../image-manifest.h1-batch-delivery.json)

The official primary cross under the reviewed Stage 1 methods has no startup completeness proofs and includes all four comparators and direct registry assignment. The two preload variants in this review are development families with pre-positioned evidence. Full protected H1 comparison, independent operation, field efficiency, H2 effects, native M2 and H3 human work remain open.

## Preparation occurrence and conditional headroom

All 146 preparation records retain an exited local invocation and a candidate-paid unit in their own profile folders. The input, request and stdout each have one repeated SHA-256 across all 146 records. The request names the endpoint, payer, batch and trust hashes. Its contents provide no independent invocation ID distinguishing the repeated calls. An operational record needs to bind a specific observed preparation and its result to the reached delivery without collapsing equal-content attempts or charging them twice. Same startup bytes and signature validity establish fixture agreement within the supplied replay.

The following are arithmetic sensitivity counts. They use the observed profile results and a hypothetical common increment to candidate cost with the same source decisions, fixed cap and 26-contact control. Treat a real attributable attempt as chargeable when independently observed.

| Additional candidate contacts per retained profile | Route-only passes | Partial preload passes | Full preload passes |
| ---: | ---: | ---: | ---: |
| 0 | 15/48 | 48/48 | 48/48 |
| 1 | 3/48 | 48/48 | 48/48 |
| 2 | 0/48 | 36/48 | 48/48 |
| 3 | 0/48 | 12/48 | 48/48 |

The independent verifier at `6ff1e1e1c5e3243a2bc354a6662abac72c5f6199` reproduces JSON SHA-256 `cfb1950c2dbb85fc45fc021ce35411994299cc4a295eeaab2c54173df9a17479` from an exact clean archive. The first check normalized away proof attachments from the new receipt while leaving the attachment field on the archived comparator receipt. The corrected check compares ordinary content on both sides and verifies all reached attachments separately. That failed probe and the altered-archive refusal are retained. [First check](first-ordinary-shape.log) · [Verifier and pin checks](provenance.log) · [Evidence checksums](SHA256SUMS)

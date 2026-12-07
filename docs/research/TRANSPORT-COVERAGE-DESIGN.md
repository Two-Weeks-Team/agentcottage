# Prospective H1 physical capture coverage check

This development design follows the registered Stage 1 methods at `d54d8a9736b106cf8db53d9ca88387e7996ff225`. It specifies the separate evidence needed to show that the captured, authenticated contacts are complete. The proposed control runs use public fixture data until the coordinator, custodian, transport observer and independent reviewer verify the actual operating scope. [Authenticated cost review](evidence/independent/h1-authenticated-costs/README.md) · [Nonce reservation model](development/attempt-nonce-journal/README.md)

## Evidence at the dispatch boundary

Pin the launch assignment, directory and registry condition before dispatch. The reservation journal binds a nonce to the exact request and assigned run. Keep distinct for each reservation the independent evidence of a physical attempt, a completed pre-send cancellation, or an unresolved boundary. A reservation alone supplies an upper bound on how many authorized sends could have occurred under the enforced one-use route. A completed pre-send refusal supplies no physical charge. A timeout or missing read-back after a verified addressed attempt retains one charge.

Keep an independently observed stream of physical attempts by authorized channel. The transport observer binds the assignment, nonce, addressed endpoint, exact raw request and disposition. Each source commits to its capture window, opening and closing sequence, a count and a content digest. For an observed request without a matching authorization, retain the separately evidenced charge and integrity violation. Match and deduplicate the streams by the run-scoped request identity. An external delivery acknowledgement and an egress receipt are evidence about the same attempt and contribute one charge. Any silence about whether a physical attempt occurred stays unresolved. A claimed last sequence by itself cannot reveal omissions after it. Closure also needs a separately observed stop and reconciliation of pending reservations, retries and attributable preparation.

The trusted launcher and the independent observer cannot establish completeness by agreeing with each other if they both miss an out-of-band route. Verify that all actors use the authorized capture boundary, including issuance, refresh and relay preparation, and that the independent path covers the complete permitted window. Bind in-window endpoints and time evidence before applying equivalent access across all four policy arms. Keep unassigned or unverifiable activity and scope failures visible before score release.

## From a charged contact to a source judgment

Reconcile the same assignment, run, request digest and nonce in the physical-attempt record, authenticated reply and actual policy input. A signed delivered or explicitly empty reply must bind the raw response to the reached endpoint. A timeout or unrecorded response needs its separately authorized observation. Apply the pinned decoder to those exact bytes and verify the input actually consumed. Preserve any rejected or superseded response and the corresponding physical charge without treating it as accepted policy evidence. The frozen R2.1 adapter keeps its reviewed literal projection.

Bind the process terminal record to the same run and its complete ordered input. Independently check the submitted selection against that record before combining it with the separately held governing label. A completed search that selects the wrong version remains an observed source error. A missing reply or terminal cannot yield source credit without the required artifact. Preserve the charged attempts, verified grants and any separately observed safety violation. In the [fixed-transport control](development/h1-reply-evidence-scope/README.md), identical signed observations and 96 matched attempts supported unchanged charges while the submitted source score changed. A future admission path must also check the consumed reply and terminal record before grading that source.

## Development qualification cases

The controls compare the independently observed attempt universe with the submitted costs and the corresponding source read-back. The proposed controls are conditional examples and have no assigned frequencies.

| Fixture condition | Expected charge and admission finding |
| --- | --- |
| Approved request, completed pre-send cancellation | No addressed charge. An independently evidenced cancellation closes the reservation. |
| Verified addressed attempt, response times out or is unrecorded | One charge. Preserve the exact response disposition and withhold a missing source judgment. |
| An inquiry appears after the common protocol's first unrecorded-response stop | Preserve both charges and the ordered evidence. Require the stop receipt and its exact pending attempt to establish prefix integrity. Withhold the affected comparison on a sequencing discrepancy. |
| One attempt appears in both authorized egress and delivery records | One charge after run and nonce reconciliation. Retain both evidence references. |
| Launcher and submitted meter omit the same request, but an independent capture observed it | Retain a physical charge and the coverage mismatch. Withhold the affected comparative score. |
| Reservation is visible, but the evidence cannot distinguish send from pre-send failure | Preserve the unresolved attempt, with a provisional charge interval of zero to one under the one-use fixture assumption. Verify the missing boundary before scoring. |
| Every source misses a potentially reachable route | A complete-looking record cannot establish a complete attempt universe. Preserve the uncovered route as a qualification failure. |
| Retry follows a charged timeout with its own fresh nonce and is independently observed | Two charges, each with a separate disposition and one allocation. |

For a fixed and fully observed 26-contact broadcast baseline, candidate costs already verified at 19 reject the 30% budget gate even if other candidate contacts or source decisions remain unresolved. With observed candidate charges at 18 and one pending send, the possible totals 18 and 19 straddle the cap, so the budget remains unresolved. This lower-bound reasoning applies only under a fixed validated denominator. Keep the joint comparison and its cost, source and safety findings separately reportable. This design adds no new experiment outcome to the registered methods.

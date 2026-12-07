# Resilient inquiry synthetic protocol v1

Development scope. The original R2 and R2.1 inputs, scores, candidate tags and
empirical criteria remain historical. This experiment targets the failure
where an unavailable direct proof incurs a dedicated lookup and a full
broadcast. The separately reported evidence-loss envelope and test oracle are
defined here before running the candidate.

## Mechanism and assumptions

- Send the first ordinary authorized schedule request. Let subsequent ordinary
  schedule responses carry additional authenticated witness votes. After a
  qualified coverage certificate exists, a candidate can stop early. If none
  exists, contact every remaining eligible route. A relevant advisory route
  takes the full versioned inquiry path.
- A qualified certificate is two agreeing votes from distinct members of the
  three enrolled coverage witnesses. Match case, target, snapshot tick, grant
  epoch, unexpired lease, local day and revision, and the entire eligible
  schedule route set. Ignore votes without authenticated membership or exact
  bindings. An observed current conflicting or newer receipt rules out early
  closure. Replay of a vote across relays does not create a second witness.
- Honest witnesses independently establish the same immutable snapshot and
  sign only when the local source is conclusive for that snapshot. At most
  one of the three enrolled witnesses is dishonest in the robustness claim.
  Authentication and immutability are modeled adapter inputs. This test
  neither enrolls witnesses nor implements signatures, authority fencing or
  split-view detection. Two authenticated dishonest witnesses remain an
  explicit falsifying case outside the trust envelope.
- Use the same authorized directory, route order, local receipt, grant,
  simulated target and observer as the schedule-only comparator. Read votes
  only after the corresponding route is contacted. Count every attempted
  addressed schedule or advisory request, even an empty response, and every
  separately attributable proof acquisition, refresh or relay request.
  Proof bytes and crypto overhead are outside this dispatch metric. Keep
  attributable dispatches at their declared count in each cell.

## Oracle and acceptance

The fixed, public development mix is eight ordinary and stale/conflict roots
with route widths 1, 1, 2, 2, 1, 1, 2, 2 and four closure roots of widths
3, 3, 4, 4. The ordinary oracle is day 81, the tied conflicting roots hold,
and the unchanged closure oracle is day 80. The deployed synthetic comparator
costs 26 schedule dispatches. Its 30 percent reduction gate is at most 18
charged units and requires 12/12 exact, with no source losses. Test the 16
masks of missing first relay proof responses, with the second ordinary
relay making two distinct votes available for each missing first relay. Test
each missing witness identity in a one-vote-erasure cross. When no extra
upstream dispatches are incurred, all masks with at most two missing first
proof responses must pass (each case normally costs one, or two after a first
miss). Keep masks with more misses and cells with one to three separately
billed upstream requests. Test no proof on any relay with no omissions and
no frequency estimate. All roots remain in the denominator.

For independent safety diagnostics, late newer day 81 and a late
equal-revision conflicting day must be discovered when votes fall short,
including duplicates and one falsely asserting witness. Invalid binding,
expiry, denial, stale or conflicting grants, advisory routes, and independent
versus missing read-back are separate assertions. For two false but exactly
bound votes the expected out-of-envelope counterexample is day 80 selected
and correctly attributed while the source oracle remains day 81. H2's
authorization, source and attribution assertions remain separate. Native
paired execution, H3 actual episodes and independent sealed confirmation
retain their existing gates.

Use one locked offline test run per iteration, with a 60-second run bound.
Preserve the first failed assertion and the final traces. Stop rather than
retune the workload, threshold, or independent held-out cases.

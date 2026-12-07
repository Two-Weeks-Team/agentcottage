# H1 capture admission before cost scoring

Development protocol · 2026-12-08

The independent replay at `27acad3` found two inconsistencies that
the root-basis ledger could accept with valid input hashes. A proof
use reference did not resolve to a retained capture, and a policy row
hid actual proof reliance. In both cases the ledger still emitted the
same totals. A cost verdict needs a check before those values enter
the ledger scoring path.

Add a development command for the retained preloaded-proof stream
format. Supply the policy, meter, allocation plan and root basis and a
separately pinned capture. The capture includes exact original broker
cell bytes, independently retained cost and allocation records, and
proof inventory references. Check the two declared arms and every
assigned arm and root. Match policy contacts to observed dispatches
and the terminal inquiry frame. Match claimed reliance and current
distinct verified witness roles to this frame. Build a proof-use
reference from the exact broker cell bytes and the arm and root.
Compare claimed proof inventory and related requests against the
retained capture. The cost comparison uses every captured charge.
Keep repeated charges and assigned failures visible.

Replay the three public root-basis profiles and preserve 18/26, 19/26
and 18/26. Use their previously assigned synthetic acquisition and
refresh contacts as the cost capture. For the refresh profile, change
and rehash the submitted proof-use reference and suppress a reliance
flag with its basis removed. The old ledger should still emit a cost
report for both; the capture-admitted command should refuse each before
score output. Also remove the separately captured refresh from the
submitted meter, plan and basis to exercise a jointly consistent
undercharge. Observe that the legacy cost report changes and the new
entry point refuses it. Probe an altered allocation, a duplicate
broker session and a missing broker session. Keep the pre-existing
ledger evidence and command intact. Stop each verification command at
60 seconds.

This development gate compares supplied records with the retained
public fixture capture. The new entry point covers the preloaded
two-arm stream. Independently authenticated proof bytes, authority and
transport records, equivalent access and the full preregistered arms
remain separate prerequisites for a fresh sealed evaluation.

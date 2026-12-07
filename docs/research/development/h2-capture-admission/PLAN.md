# H2 capture admission before scoring

Development protocol · 2026-12-08

The independent [H2 review](../../../GOAL.md#private-draft-submissions)
recovered the real failed attempt from the public local capture. A
correctly rehashed record with a fabricated audit attempt reference
still entered the v3 scorer. Its independently checked capture did
not support the submitted reference.

Add a development entry point that takes three separately pinned
inputs. Use the existing v3 records and oracle and a capture envelope
containing each assigned inquiry, authority, execution, observer and
audit receipt. The v3 scorer runs only
after admission. The capture envelope binds each assignment's run,
case and target. Compare the terminal inquiry decision, the captured
authority at execution, the writer result, any accompanying runtime
observation, and the independent audit before accepting submitted
fields. Require complete and unique scope coverage. Keep the old
scoring commands and first result bytes.

Successful audit reads must match their submitted typed disposition
and read-back, including absence on the expected target. An unresolved
audit binds to the digest of the exact captured attempt receipt and
the independently captured failure disposition. The unresolved
assignment remains present and leaves effect and confirmation
judgments open. An incomplete but admitted bundle exits 1 with a score,
an admitted audited bundle exits 0, and an input that conflicts with
a pinned capture exits 2 with empty stdout.

The independent capture may classify a read-back as ambiguous after
a successful process exit. The other unresolved reasons require a
nonzero exit.

For the development run, reuse the public first capture for the three
H2 audit states. Supply the prescribed synthetic authority from each
fixture's published scope and fixed pre-execution grant. Preserve its
fixture origin explicitly. Preserve same capture bytes across the
negative controls. Change and rehash each of the submitted attempt
reference, source, execution grant and claimed audit disposition.
Exercise failure for missing or duplicate run captures, and preserve
legacy v3 behavior. Keep the original incomplete and audited controls
and their denominators. Bound local verification commands to 60
seconds.

These checks reconcile supplied developer or custodian inputs. A
fresh sealed study requires separately authenticated and complete
capture of authority, target and audit actors and attempts before
this entry point can substantiate an observed result.

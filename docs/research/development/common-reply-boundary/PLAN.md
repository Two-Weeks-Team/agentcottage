# Contact-boundary response validation development

This follows the Stage 1 methods review at
`ba613a5:docs/research/evidence/independent/2026-12-07-STAGE1-METHODS-REVIEW.md`.
The frozen R2.1 release at `4a54d16`, its old bridge at `6a0da4f`
and the new H1 crossed score at `c82772c` retain their versions.
All inputs below are public development controls.

## Broker admission and disposition

1. Record the addressed attempt before inspecting the reply. Pass the
   expected case-directory digest, sequence, endpoint, route or registry
   channel and approved origin reference to one Rust decoder through
   launcher arguments.
   Each bounded public reply frame carries the schema, sequence,
   endpoint and one tagged outcome. The approved origin reference
   represents an authenticated adapter input in development. Live
   endpoint authentication and independent control of this input stay
   outside the tested fixture.
2. For a delivered route, require the approved origin, structurally
   valid typed receipt, and typed attachments. Preserve valid attachment
   bytes for the modern policy's own cryptographic checks. Route
   failure from a mismatched origin, malformed payload, wrong channel
   or mismatched request stops the synchronous run immediately. Keep
   the spent contact and withhold a terminal source decision.
3. Preserve explicit empty, timeout and unrecorded outcomes. An
   explicit empty reply requires an approved origin and projects to
   a delivered null receipt. Timeout projects to unavailable for the
   current stream and null for the frozen legacy input. An unrecorded
   reply marks an integrity gap and stops before the next request.
4. A registry response transports literal legacy coverage JSON with
   a separate origin reference. A verified and representable claim
   passes the literal case ID, tick, revision, day and route IDs.
   The frozen policy checks binding against the public directory.
   Unrepresentable claims and origin mismatch each record a reason
   and project null coverage. They finish the charged registry
   attempt and allow legacy fallback. The decoder receives no
   private source truth and fills no coverage fields.

## Prospective probes

- In one four-route case, an invalid first receipt, a wrong-origin
  first route reply and an unrecorded first reply each make both the
  pinned stream schedule arm and the signed frozen schedule arm stop
  after one charged dispatch. Capture terminal status and refusal.
- Complete empty and timeout controls each issue all four contacts.
  They retain distinct broker outcomes. Report each policy's exact
  resulting source disposition separately.
- A candidate-facing empty route may still carry previously signed
  witness attachments. It must preserve both the completed empty
  receipt and the original proof bytes. Verify the signed pair on the
  second route of the existing ordinary development case.
- In a closure case, capture a verified literal legacy claim, a
  structurally representable wrong tick, an origin mismatch and a
  missing legacy field. The frozen arm skips only with the binding it
  accepts. Preserve the paid registry request plus any fallback.
- Re-run the original pinned and frozen development compatibility
  probes against their archived outputs. Keep red, first, repeat and
  hashes. A fixture replay supplies neither actual endpoint identity
  nor a primary result.

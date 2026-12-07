# Independent M2 request-deadline review

Review development head `eb3b7b0e65c5ef9b061bc54e6e0b38c841cf464e` against parent `d9a238da8c8a3dfcdc5e373917fd7d701abfdd10` and the prior delayed-request control at `d3bd1728545beb7277fe98fc62c2d6e8b4c2761b`. Review both implementation and operational scope in a selective exact archive with locked offline tools. Keep the author's checkout read-only.

1. Verify all manifest entries, format, Clippy, the unchanged original M2 behaviors and the candidate's full test count.
2. In a scratch-only test, sign a live short request and hold the origin writer lock. Require evidence that the verified request reached the busy SQLite transaction before expiry. Release the lock only after the request expires. Expected result is the exact expiry error, reserved journal, no recoverable start and unchanged target. A subsequently signed request can still issue once.
3. Separately allow the origin to issue while a short request is valid. Let the returned start expire before its first application. Expect no effect, a held origin and byte-identical recovery of the existing receipt. A newly signed request must not issue a second start. Keep this case separate from a request expiring before issuance.
4. Confirm the scope of the signed stale-epoch refusal with two distinct executor requests against the same revoked preparation. Check whether its verification can identify the triggering request, independent of transport logs. Preserve the finding and the distinction between an epoch refusal and authenticated delivery of a specific request.

Use only disposable local journals, keys and target bytes. The authority clock and short deadlines are part of the local model. No real Orca outage, delivery, queue state, clocks, permissive actor binding, effect or successor receipt can be inferred. Keep the actual paired ticket and terminal disposition gate open.

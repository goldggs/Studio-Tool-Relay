# Current request contract

This is a Rust library contract, not a published HTTP API. HTTP routes remain planned. Runtime argument validation is implemented in the catalog adapter. Test tool `fixture_edit` is synthetic, not a Roblox tool.

## Identity

An ID is 1-128 ASCII letters, digits, underscores, hyphens, or dots. A call includes
a tool ID, opaque resolved Studio target, and JSON-object arguments. The envelope
rejects unknown fields. Submission checks a nonempty bounded target without control
characters. This is not proof of tool existence or semantic validity.

The catalog adapter validates the resolved target and tool schema before submission through Relay. Live target discovery is still pending. Do not expose the raw library as an authenticated-ready API.

## States

- Allow -> Ready; Ask -> PendingApproval; Deny -> Denied.
- PendingApproval -> Ready only through exact local approval.
- PendingApproval -> Rejected with an optional note through local rejection.
- Ready -> Executing once, subject to a current policy check.
- A change from Allow to Ask returns an unapproved Ready request to PendingApproval.
- Current Deny overrides even earlier approval.
- Executing -> Completed when the outcome is known, or OutcomeUnknown otherwise.

Completed means a known outcome, not necessarily success. Result/error storage and
explicit pre-dispatch failure, expiry, cancellation and disconnect transitions are
not implemented yet. Do not use the state machine for real calls until those
contracts and the execution adapter are complete.

## Duplicates

Same ID and identical call returns the original record without another execution.
Same ID and a different tool, target, or arguments conflicts. A failed response does
not authorize a new execution. Unknown outcomes cannot be restarted via begin.

All records count toward a constructor-supplied capacity; they are never silently
evicted. Duplicate lookups still work at capacity. There is no durable history or
cross-restart guarantee. The future HTTP layer also needs byte/depth limits; record
count alone does not bound payload memory.

## Notes

Rejection notes are optional, at most 2048 UTF-8 bytes, and currently reject control
characters. They are stored separately from state labels and change no permissions.
The user may submit revised work, but it is a new request requiring normal checks.

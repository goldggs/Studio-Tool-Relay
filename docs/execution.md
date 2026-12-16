# Local execution owner

`execution::Session` owns one MCP client, one immutable catalog, local policy, and
request/result records. It is the preferred entry point for the production TUI/runtime.
The Phase 2 mock instead supplies synthetic timed completions to the same Relay
core; it does not spawn a Studio process. See mock-testing.md and architecture.md.
It adds no network listener, authentication, GUI, or automatic reconnect.

## Integration sequence

1. Construct a trusted local process `Command` and call `Session::connect` with an
   MCP timeout, policy, and `requests::Limits`. Startup performs bounded MCP
   initialize/discovery and compiles the catalog. Startup is currently blocking.
2. `submit(id, call)` validates the exact prepared payload before storing it.
3. Render `get(id)` to review the immutable tool, target, and arguments. Local-only
   `approve` or `reject` can resolve Ask. Never expose these as agent API actions.
4. `start(id)` rechecks expiry/policy and enqueues one call without waiting for child
   I/O. It returns false if policy instead moved it to Ask/Denied; it does not skip
   review. A second start while a call is active returns Busy without changing it.
5. Call `poll()` regularly from the event loop. It sweeps queued expiry, receives a
   bounded result, persists the final outcome, and returns the completed ID. It
   never auto-starts the next request or retries an operation.
6. Read status/outcome through `get(id)`. Identical re-submission retrieves the same
   record; it does not invoke Studio again.

Shortcuts, command palette actions (if included), and UI buttons must invoke these
same typed operations rather than inventing independent policy/approval behavior.
The lower-level Relay/Requests APIs remain available for tests. Do not route remote
requests directly to their approval/finish methods.

## Cancellation and disconnect

Before dispatch, `cancel(id)` marks only that queued request Cancelled. The transport
remains usable. Expired, rejected, denied and completed records are not reactivated.

For the active request, cancellation closes the entire MCP transport session:
- The active record becomes OutcomeUnknown with cause Cancelled.
- Queued records become Failed/NotDispatched (or remain Expired if already due).
- Completed/rejected/denied/cancelled records and their outcomes remain unchanged.
- New IDs are refused. Existing records remain available for recovery.
- Late process responses are ignored and cannot overwrite those records.

Explicit disconnect and post-enqueue transport failures use the same retirement
path. A timeout, malformed frame, wrong response ID, or invalid tool-result envelope
stores uncertainty automatically; callers no longer need to remember a manual
`finish(false)`. Known JSON-RPC errors are retained without automatically retiring
a still-framed transport. They are not proof of no partial changes.

This is conservative session retirement, **not MCP cooperative cancellation**.
No `notifications/cancelled` handshake or rollback guarantee is implemented. Killing
the local MCP process does not prove Studio stopped an already-received command.
MCP itself permits cancellation to race with completion or be ignored for operations
that cannot be cancelled:
https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/cancellation
The current adapter negotiates 2025-11-25; no newer-version support is implied by
this design reference.

## Timing and ownership limits

The MCP worker performs writes and reads; `start` does not wait on those pipes.
`poll` checks a monotonic deadline when no response is available. A received result
is a known outcome even if the owner was late polling. A paused event loop cannot
enforce a wall-clock kill until it resumes. The future runtime must poll reliably;
this is not a watchdog or a hard real-time guarantee.

Immediate-child kill/reap is synchronous. Windows Job Object descendant ownership,
and bounded process diagnostics still need implementation. Idle child exit,
catalog-change notices and notification floods are now continuously observed by
the reader, checked before new dispatch and on each idle poll, and retire the
session. Reconnect never reuses an old catalog or pending approval. Real Studio
verification remains a release gate.

Dropping a session closes the child, but dropping also discards all in-memory
records. Persisted audit logs and crash recovery are separate unfinished work.

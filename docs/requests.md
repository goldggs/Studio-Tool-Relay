# Request lifecycle contract

This is a local Rust contract, not a published HTTP API. Use
`execution::Session` as the execution owner. `Relay` validates calls; `Requests`
is its lower-level, single-owner state machine, not an authorization boundary.

## Identity and validation

An ID is 1-128 ASCII letters, digits, underscores, hyphens, or dots. A call carries
an exact tool ID, an opaque resolved Studio target, and JSON-object arguments.
The envelope rejects unknown fields. Catalog validation precedes storage/approval.
Live target discovery remains pending. See [catalog profile](catalog-and-mcp.md).

The prepared call, including any schema-declared target injection, is immutable.
An approval authorizes only that record. There are no session approval grants.

## State transitions

| Current state | Event | Next state |
| --- | --- | --- |
| New | Allow / Ask / Deny | Ready / PendingApproval / Denied |
| PendingApproval | Exact local approval | Ready |
| PendingApproval | Local rejection, optional note | Rejected |
| PendingApproval or Ready | Queue deadline reached | Expired |
| PendingApproval or Ready | Cancellation before dispatch | Cancelled |
| Ready | Current policy tightened to Ask, no exact approval | PendingApproval |
| Ready | Current policy Deny | Denied |
| Ready | Authorized dispatch | Executing |
| Executing | Known tool result or JSON-RPC error response | Completed |
| Executing | Enqueue refused before child I/O | Failed, NotDispatched |
| Executing | Accepted I/O then timeout/corruption/disconnect | OutcomeUnknown |
| Executing | Local cancellation/session disconnect | OutcomeUnknown |
| Queued | Session retired before dispatch | Failed, NotDispatched |

**Completed means a known response, not success or absence of partial effects.**
An `isError: true` tool result and a JSON-RPC error are retained distinctly. Never
retry a write merely because the returned response was an error.

All terminal records are immutable. A late response cannot overwrite cancellation,
uncertainty, rejection, expiry, or an already completed outcome. Expiry never turns
executing work into safely not-dispatched work.

## Deadlines

The default queue lifetime is 30 seconds from first submission. It covers waiting
for approval and Ready work waiting for dispatch. Duplicates, approval, and policy
changes never renew it. Approval and dispatch enforce expiry even without a prior
poll. `Session::poll` also sweeps queued expiry; the UI must call it regularly.

The core accepts a trusted local `Instant` for deterministic tests. The coordinator
uses the monotonic system clock; no remote timestamp may control these checks.
Expiry is unrelated to the MCP execution timeout supplied at session connection.

## Retained outcomes

`Record::outcome` stores one of:
- `ToolResult { result }`: upstream result JSON, including text/images and isError.
- `ProtocolError { code }`: a known JSON-RPC error response, not a transport error.
- `NotDispatched { reason }`: no child I/O was enqueued for that operation.
- `Unknown { reason }`: possible side effects; do not automatically replay.
- `ResultUnavailable { is_error }`: a known tool result exceeded the retention
  budget. State remains Completed, the error flag is preserved, and replay remains
  forbidden. No silent truncation, false success, or replacement of earlier results.

Rejected notes live in the Rejected state, not the upstream result field. They are
optional, at most 2048 UTF-8 bytes, reject control characters, and edit no policy.

Default limits (`requests::Limits`):
- 128 records; existing callers may select a different capacity.
- 32 KiB serialized prepared call per record.
- 64 KiB serialized result per record.
- 8 MiB aggregate serialized retained tool results.
- 30-second queue lifetime.

Limits measure JSON bytes, not exact heap use. There is no eviction: at record
capacity, refuse new IDs while retaining all previous identities and outcomes.
Small state/error metadata and rejection notes are bounded separately by record
count/note size. The HTTP ingress still needs its own byte/depth checks.

## Duplicate recovery

Same ID and same prepared call returns the original record, including at capacity
and after session retirement. A changed payload/target/tool conflicts. A duplicate
never resets approval, deadline, or result and never dispatches again.

After session retirement, look up existing records; new IDs are refused. Restart
loses this in-memory history. A new process/session cannot promise that an old
write did not happen. No exactly-once guarantee across crashes, or across different
IDs deliberately representing the same action, is claimed.

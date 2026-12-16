# HTTP API v1 contract

Phase 4 implementation contract. **No HTTP server is implemented yet.**

## Authentication and session identity

Every route requires `Authorization: Bearer <token>`, including health, discovery,
and status. No URL/query/body credentials, cookies, or permissive CORS. Return
`Cache-Control: no-store`. Generic 401 errors disclose nothing about tools/state.

Authenticated health returns an opaque process/catalog `session_id`. Send it as
`X-Relay-Session` for submission and request lookup. Mismatch returns 409 without
dispatch. It is an identifier, not an authentication credential. A restart creates
a new ID; the client cannot assume old writes did not happen.

## Routes

| Method | Route | Purpose |
| --- | --- | --- |
| GET | `/v1/health` | Session ID, transport readiness and protocol/API version |
| GET | `/v1/tools` | Discovered names, descriptions, schemas, current permissions |
| GET | `/v1/tools/{name}` | One exact schema/permission, no fuzzy dispatch |
| POST | `/v1/requests` | Validate and store one request; immediate status response |
| GET | `/v1/requests/{id}` | Original payload, state, refusal note and retained outcome |

No remote approval, rejection, permission editing, shell, or config route.
Cancellation remains local in v1. Do not revive the historical `/v1/call` prototype
as an independent execution path.

## Submission

Synthetic example, **not an actual Roblox tool or schema**:

```json
{"id":"request-001","call":{"tool":"fixture_edit","studio_id":"explicit-target","arguments":{"code":"synthetic example"}}}
```

Reject unknown envelope fields. Never coerce parameters, drop unknown keys,
substitute tool names or select an ambiguous target. Schema-declared target
injection is visible in the immutable prepared payload shown for approval.

New accepted record: 202. Identical ID/prepared call: 200 with the original record
and deadline. Changed tool/target/arguments under that ID: 409. Lookup of any known
record, including rejected/failed/unknown, returns 200. Missing ID: 404; lookup never
executes. After retirement, refuse new IDs but retain old records until exit.

## Authenticated errors

```json
{"error":{"code":"invalid_arguments","execution":"not_dispatched","fields":[{"path":"/count","schema_path":"/properties/count/type","expected":"integer","received_type":"string"}],"next":"Inspect the tool schema and correct the arguments."}}
```

`next` is fixed bridge recovery guidance, not untrusted Studio prose. Expected
values come from bounded schema fragments, not raw received values. No stack
traces, tokens, or secret values in error messages.

| HTTP | Code | Recovery |
| --- | --- | --- |
| 400 | malformed_request | Correct envelope; not dispatched |
| 401 | unauthorized | Correct authentication; no other details |
| 404 | unknown_tool | Discover actual tools |
| 404 | unknown_request | Do not infer absence of an old write after restart |
| 409 | request_conflict | Resolve identity/payload conflict, never overwrite |
| 409 | session_mismatch / session_closed | Recover existing status; no blind replay |
| 413 | request_limit | Reduce size/depth |
| 422 | invalid_arguments / target_conflict | Correct fields; normal approval still applies |
| 429 | capacity / rate_limit | Respect retry guidance and request identity |
| 503 | unavailable | Check session state; a missing response is not proof of no effects |

These are planned HTTP mappings, not already exported Rust enums. Preserve tool
isError, protocol errors, refusal notes, missing retained output and transport
uncertainty distinctly. A denial never suggests routing around the user.

## Limits and recovery

Initial ingress ceiling: 40 KiB JSON, depth 32, no compression or batching. Stricter
prepared-call/schema budgets apply after parsing. Authentication and network
connection/rate/time budgets must precede expensive work. The specific network
limiter implementation remains Phase 4 work, not protection supplied by this doc.
One Studio call executes at a time. Clients poll an existing request after a lost
response; never create a new ID to retry an uncertain write. There is no durable
cross-restart exactly-once guarantee. No SSE transport is required.

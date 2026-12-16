# Catalog validation and MCP profile

## Validation entry point

`execution::Session` owns the client and wraps Relay, which prepares each immutable
call before request storage/approval. Lower-level Requests is not an agent API.
Discovery is authoritative for available tool names/descriptions/schemas, not a
parallel invented catalog. Unknown tools fail without guessing or substitution.

A target is explicit. Inject studio_id only when declared as a root schema property;
reject a conflicting supplied target instead of overwriting it. The prepared
arguments reviewed by the user are exactly those retained/forwarded. Root-ref-only
target schemas may require an explicit studio_id argument. Live target enumeration
and real Studio bootstrap behavior still need the Windows probe.

## Finite offline schema profile

The maintained jsonschema crate has default features disabled: no HTTP or file
resolver. Local references are handled by that validator after a finite profile
check, not by a partial hand-written JSON Schema validator.

Supported dialects:
- Default / explicit https://json-schema.org/draft/2020-12/schema.
- Explicit https://json-schema.org/draft/2019-09/schema.
- Explicit http://json-schema.org/draft-07/schema#.

Internal acyclic `#/...` JSON Pointer references are supported. Each referred target
must be a schema; total traversal is bounded, including repeated references.
Recursive, external, named-anchor/dynamic references, custom base IDs and vocabulary
extensions are rejected. Traversal checks schema positions, not property names or
example strings, so a literal property named $ref is not mistaken for a reference.
Percent-encoded URI fragment aliases are not part of this initial pointer profile.
Unsupported/invalid/duplicate schemas reject the catalog atomically, never silently
disable validation for a tool. Schema-defined additionalProperties behavior is
honored; no arbitrary dropping/coercion of arguments.

Budgets:
- 256 tools, 1 MiB aggregate serialized catalog, 4 KiB description/tool.
- 32 KiB/schema and prepared argument object.
- JSON depth 32 and 4096 visited JSON nodes. Schema containers allow 1024
  entries (including enums); agent argument containers remain capped at 256.
- At most 512 schema-position visits, reference stack depth 16.
- Regex backtracking 10,000; compiled regex 256 KiB and lazy DFA cache 1 MiB.
- At most 8 errors; each instance/schema path at most 512 characters.
- Expected-value fragments at most 256 encoded bytes, plus received type only.

Errors do not echo received values. Expected schema fragments are not user input
values; render all external strings safely. Library/dialect format defaults apply;
not every annotation/custom format is asserted. These are finite compatibility
and resource controls, not a formal CPU/heap sandbox or full arbitrary JSON Schema
support. Independent adversarial review/process isolation remains later hardening.

## Stdio client and idle observation

`mcp::Client` launches a trusted local Command, never shell text from an agent.
Reader and writer run separately so stdout is continuously observed, including
while idle. Writer channel capacity 1; event channel capacity 16; one active call.
A sticky fault records EOF, catalog change or event overflow even when the channel
is full. Fault storage is bounded. No retries or automatic reconnect.

Implemented:
- Initialize, require protocol 2025-11-25 and tools capability, then initialized notice.
- Bounded paginated discovery with repeated-cursor detection.
- Newline-delimited frames: 64 KiB normally, bounded 2 MiB incoming frames only
  while awaiting tools/list. Outbound stays 64 KiB. The reader rechecks the active
  limit after each blocking read. JSON-RPC version/ID/result-error checks remain.
  The 16-event queue can retain up to 32 MiB of raw JSON during discovery, plus
  parsed representation/clone/allocator overhead; not a formal heap quota.
- Nonblocking tool start/poll, plus blocking convenience for tests.
- Basic result shape validation: content array, optional boolean isError. Full
  output-schema/content-block validation and actual image decoding remain later.
- Preserve result JSON, text/images, isError and distinct protocol error codes.
- Observe EOF, tools/list_changed and notification floods while idle. Session checks
  before submission/approval/start and on each poll; retire queued approvals rather
  than reusing them across a changed catalog. A concurrent change after dispatch
  cannot guarantee no side effects and is treated conservatively if outcome is lost.
- Kill/reap immediate child on timeout, corruption, explicit retirement or drop.

Session::poll expires queued requests, records results/uncertainty and retires
failed sessions automatically. Event-loop polling is required; this is not a hard
real-time watchdog. The client observes no filesystem/network resources directly.

Not yet production Studio integration: no version fallback, server-initiated
requests, cooperative MCP cancellation, descendant Job Object, bounded stderr
capture, large-media retrieval or full output-schema checks. Stderr is currently
discarded. A grandchild retaining pipe handles can delay detached I/O thread exit;
Windows descendant ownership is a later-phase gate. Raw content is untrusted data,
not display-safe text or instructions.

## Tests and live probe

`cargo test --locked --all-features` enables the opt-in mock-mcp binary from
 tests/support/mock_mcp.rs. It is not in the default app build and implements no
real Roblox tools. Its image data is synthetic, not proof of rendering. Tests cover
schema errors, references, discovery/pagination, protocol/tool errors, malformed/
oversized output, timeouts, disconnects, idle catalog changes and notification floods.

`cargo run --locked --example probe_studio` is Windows-only and sends discovery,
not tools/call. The guided harness subsequently verified real enumeration, state,
hierarchy and JPEG content; see evidence/windows-live-content-pass.md. This is
not production all-tool integration coverage.

The guided developer harness has an explicit synchronous
`call_with_response_limit` helper, capped at 8 MiB, for the separately consented
screenshot check. It restores the ordinary limit and cannot alter an active call.
This is trusted local test plumbing, not an HTTP caller option or production
large-media retrieval. See verification.md for its queue/memory bounds.

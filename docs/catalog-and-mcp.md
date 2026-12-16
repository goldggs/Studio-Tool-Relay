# Catalog validation and mock MCP

## Entry point

`execution::Session` owns execution and wraps `Relay`, the validating local coordinator. Construct a `Catalog` from actual
`tools/list` results, then submit through `Relay::submit`. This prepares the exact
payload before it can appear for approval. Lower-level `Requests` remains a pure
state-machine primitive, not a public transport entry point.

`Catalog::prepare` rejects unknown tools without name guessing. It checks the
resolved target, injects `studio_id` only when declared as a root schema property,
and rejects a conflicting supplied target instead of overwriting it. The retained
and forwarded arguments are the same prepared payload the user must review.

Schemas come from discovery, not an independently maintained Roblox tool catalog.
The catalog is immutable for one session. Reconnection/catalog replacement needs a
new coordinator; pending approvals must not cross that boundary. The eventual
runtime must enforce this ownership rule when it implements reconnect.

## Supported validation profile

The maintained `jsonschema` crate compiles runtime validators with default features
disabled. No HTTP resolver, file resolver, or bundled TLS client is enabled.

- Default dialect: Draft 2020-12.
- Explicit dialects: `https://json-schema.org/draft/2020-12/schema` and
  `http://json-schema.org/draft-07/schema#`.
- All references (`$ref`, `$dynamicRef`, `$recursiveRef`), custom base IDs (`$id`),
  and custom vocabularies are conservatively rejected in this increment.
- This reference check scans the full schema JSON, so a literal property/example
  using one of those names is rejected too. This is a documented compatibility
  restriction, not complete general-purpose JSON Schema support.
- Compilation fails the whole catalog on invalid/unsupported or duplicate tools.
  No unsupported tool silently becomes executable without validation.
- `additionalProperties` follows the advertised schema; unknown argument keys are
  not arbitrarily dropped or rejected when that schema allows them.
- Format handling follows the dialect/library defaults. Not every annotated format
  is asserted, and no claim of validating custom format semantics is made.

Bounds: 256 tools, 32 KiB per schema and prepared argument object, nesting depth 32,
8 field errors per response, and regex backtracking limit 10,000. Errors contain
instance and schema JSON Pointer paths instead of validator prose that could echo
secret values. They do not currently include fuzzy suggestions or complete expected
value descriptions. Those remain agent-ergonomics follow-up work.

These limits are not a hard CPU/memory sandbox. In particular validation compilation
has no hard wall-clock isolation yet. Before public exposure, add ingress byte/depth
checks, total catalog budgets, and adversarial validation-resource tests.

## Stdio client

`mcp::Client` launches a trusted local `Command` with piped stdin/stdout. A bounded
worker channel performs both writes and reads, and the caller waits with a deadline.
There are no automatic retries or shell commands derived from agent requests.

Implemented:
- Initialize, verify exact protocol version `2025-11-25` and tools capability, then
  send `notifications/initialized`.
- Discover tools with bounded pagination and repeated-cursor detection.
- Forward `tools/call` using the prepared name and arguments, through blocking test
  convenience or nonblocking start/poll operations with only one active call.
- Bound each newline-delimited frame to 64 KiB and tolerate at most 16 notifications
  while awaiting one response.
- Check JSON-RPC version, response ID, and exclusive result/error shape.
- Preserve tool result JSON, including text, image blocks, and `isError`.
- Distinguish JSON-RPC error codes from transport/protocol failures.
- Kill and reap the immediate child on timeout, corrupt response, or drop.

Limitations:
- This is a controlled-child test adapter, not yet the production Windows launcher.
- No version fallback, server-initiated requests, output-schema validation, image
  decoding, large-result retrieval, or cooperative MCP cancellation yet. The client
  checks basic result envelope shape (content array and optional boolean isError),
  not every content-block schema. Local session cancellation is documented in execution.md.
- The low-level client returns responses; `execution::Session` now retains outcomes,
  handles uncertainty, and retires failed sessions automatically. Runtime code should
  use that owner rather than manually coordinating begin/call/finish.
- Stderr is discarded in this increment. Bounded, sanitized diagnostics are pending.
- Windows Job Object descendant ownership is pending. A grandchild retaining pipes
  can outlive the immediate child and delay the detached I/O worker's termination.
- Raw result JSON is untrusted data, not display-safe text or instructions.

## Tests

```sh
cargo test --locked --all-features
```

`test-fixtures` enables a synthetic `mock-mcp` binary from
`tests/support/mock_mcp.rs`. It is not part of the default application build and
implements no real Roblox tools. The process tests use Cargo's binary path, not a
shell or Python installation.

The fixture exercises initialization, discovery, pagination, tool errors, protocol
errors, malformed/oversized frames, wrong response IDs, slow calls, and disconnects.
Its image block is synthetic data, not proof of image rendering.

# Architecture

## Current module map

| File | Responsibility |
| --- | --- |
| `src/main.rs` | Explicit mock-only CLI, no production relay startup |
| `src/model.rs` | Identifier, resolved call envelope, permission and state types |
| `src/policy.rs` | Exact tool-name policy lookup; unknown default Ask |
| `src/config.rs` | Bounded YAML parsing, validation and staged in-memory replacement |
| `src/schema.rs` | Finite schema graph/reference/resource profile |
| `src/catalog.rs` | Immutable discovered tool catalog and offline argument validation |
| `src/relay.rs` | Local coordination; validation before request storage/approval |
| `src/mcp.rs` | Bounded controlled-child stdio MCP client |
| `tests/support/mock_mcp.rs` | Opt-in synthetic subprocess, not a real Studio adapter |
| `src/execution.rs` | Local start/poll owner; result retention, cancellation and session retirement |
| `src/settings.rs` | Bounded configuration worker, validated load and atomic compare/replace save |
| `src/ui/app.rs` | Typed local actions, focused approval, drafts and bounded typed events |
| `src/ui/mock.rs` | Explicit timer-driven mock, reusing Relay validation/policy/lifecycle |
| `src/ui/render.rs` | Read-only domain presentation, escaped full JSON, UI viewport clamps |
| `src/ui/runtime.rs` | Bounded event/render loop and terminal lifetime/restoration |
| `src/requests.rs` | Single-owner request lifecycle and duplicate detection |
| `tests/requests.rs` | Behavioral and adversarial core tests using synthetic tools |

No HTTP, terminal, filesystem, process, or network behavior belongs in the domain/state core. The MCP module is a separate process adapter. See [its contract](catalog-and-mcp.md).

## Planned adapters

- Catalog follow-up: live Studio profile verification and independent adversarial hardening.
- MCP worker: owns serialized stdio and correlates results.
- HTTP: auth, resource limits, validated envelopes, status/result retrieval.
- TUI: mock now implemented; real Session adapter wiring remains Phase 3.
- Config: parser, bounded worker and atomic persistence now implemented; Windows ACL
  and hostile-filesystem hardening remain later work.
- Tunnel/process: child lifetime and Windows Job Object ownership.
- Distribution: verified downloads and safe Windows updates.

These are boundaries, not instructions to pre-create empty modules. Add concrete
interfaces as vertical slices need them. The future worker must serialize policy
changes with dispatch. External code must never be allowed to invoke local approval
methods through a remote route.

## Extension recipe

1. Identify the owning boundary and an observable acceptance check.
2. Add typed events/data only where necessary.
3. Add tests for success, invalid input, and interrupted execution.
4. Wire one action through the UI/adapter without duplicating policy logic.
5. Update status and contract docs. New discovered tools do not auto-run by default.

## Phase 2 ownership

The UI owns one explicit timer-driven `Mock`, not a live `execution::Session`.
Mock delegates preparation/approval/rejection/dispatch recheck/expiry/retention to
`Relay`; its timer only supplies synthetic completion/failure events. Cancellation
of executing work retires the adapter, not the core's queued-only cancel method.
No real MCP subprocess is spawned. Phase 3 must retain the same semantics when it
connects the existing real Session and adds Windows lifecycle ownership.

The main thread owns all request and policy actions. A separate bounded worker owns
configuration reads/saves and returns typed acknowledgements; only the main thread
activates policy. Drawing may clamp viewport offsets, never mutate a request,
settings draft, permission or execution state. Activity accepts typed enum events
only, preventing upstream secrets from entering it. Local exact review is separate.

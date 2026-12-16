# Architecture

## Current module map

| File | Responsibility |
| --- | --- |
| `src/main.rs` | Explicit nonfunctional development entry point |
| `src/model.rs` | Identifier, resolved call envelope, permission and state types |
| `src/policy.rs` | Exact tool-name policy lookup; unknown default Ask |
| `src/config.rs` | Bounded YAML parsing, validation and staged in-memory replacement |
| `src/schema.rs` | Finite schema graph/reference/resource profile |
| `src/catalog.rs` | Immutable discovered tool catalog and offline argument validation |
| `src/relay.rs` | Local coordination; validation before request storage/approval |
| `src/mcp.rs` | Bounded controlled-child stdio MCP client |
| `tests/support/mock_mcp.rs` | Opt-in synthetic subprocess, not a real Studio adapter |
| `src/execution.rs` | Local start/poll owner; result retention, cancellation and session retirement |
| `src/requests.rs` | Single-owner request lifecycle and duplicate detection |
| `tests/requests.rs` | Behavioral and adversarial core tests using synthetic tools |

No HTTP, terminal, filesystem, process, or network behavior belongs in the domain/state core. The MCP module is a separate process adapter. See [its contract](catalog-and-mcp.md).

## Planned adapters

- Catalog follow-up: live Studio profile verification and independent adversarial hardening.
- MCP worker: owns serialized stdio and correlates results.
- HTTP: auth, resource limits, validated envelopes, status/result retrieval.
- TUI: typed actions and read-only rendering of state; no business logic in draw.
- Config: YAML parsing, cross-field validation, atomic persistence.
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

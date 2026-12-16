# Development status

## Current increment

The local execution lifecycle is implemented against the mock MCP process. Phase 0
feasibility gates, production integration and the interactive UI remain open.
Neither a finished app nor a security-reviewed release is being declared.

Implemented:
- Typed envelopes, catalog/schema validation before approval, exact local approval
  and rejection notes, and dispatch-time policy checks.
- Immutable request records, session-memory duplicate detection, record capacity,
  prepared-call size bounds and typed completion/outcome records.
- Monotonic queue expiry enforced at approval/dispatch as well as owner polling;
  duplicate submissions and approval never extend the original deadline.
- Bounded result retention, explicit result-unavailable markers, and known protocol
  errors distinct from tool errors and uncertain transport outcomes.
- Nonblocking start/poll execution owner with one active MCP call. Queued cancel is
  safely not-dispatched; active cancel retires the session conservatively as unknown.
- Automatic session retirement on failed in-flight transport: preserve active
  uncertainty, fail queued work without dispatch, keep terminal records immutable,
  refuse new IDs, and retain old records for recovery.
- Controlled-child initialize/discovery/pagination/calls, basic result-envelope
  checks, bounded framing, response correlation and immediate-child cleanup.

46 integration tests pass in the Linux workspace on Rust 1.85.1. Formatting and
Clippy with warnings denied pass. The preceding catalog/MCP commit `871947f` passed
GitHub CI on Windows and Linux. Check the new commit's workflow after push; older
results do not verify current changes on Windows.

See [request lifecycle](requests.md), [execution owner](execution.md), and
[catalog/MCP profile](catalog-and-mcp.md) for exact contracts and limitations.
The default executable remains an explicit nonfunctional placeholder.

## Outstanding before a usable prototype

- TUI layout and interaction review, ratatui rendering/event loop, local settings
  and policy editing, Unicode/color/fallback handling and terminal cleanup.
- YAML config and limits validation, audit logging and safe persistence.
- Broader schema/reference compatibility, hard validation-resource isolation,
  continuous idle transport/catalog-change observation and revision handling.
- Authentication, HTTP API, ingress byte/depth budgets and remote recovery contract.
- Real Windows/Studio startup, live target discovery and default-permission inventory.
- Windows descendant process ownership, bounded sanitized stderr diagnostics,
  tunnel, download verification and safe updater.
- Actual Windows Studio and Arena-to-tunnel-to-relay verification.

There is no durable recovery across restart, automatic reconnect, or cooperative
MCP cancellation. Session shutdown is not proof that Studio stopped a command.

The official Roblox docs were checked on 2026-12-15 and describe the built-in MCP
entry point as `cmd.exe /c %LOCALAPPDATA%\\Roblox\\mcp.bat` on Windows:
https://create.roblox.com/docs/studio/mcp . No live Windows Studio test has been
performed. The adapter currently supports only protocol 2025-11-25, not yet verified
against real Studio.

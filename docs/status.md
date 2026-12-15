# Development status

## Current increment

Phase 1 foundations now include catalog validation and a real stdio subprocess
fixture. Phase 0 feasibility gates and Phase 1 lifecycle work remain open; neither
phase is being declared complete.

Implemented:
- Typed envelopes, immutable records, exact approval/rejection notes, dispatch-time
  policy checks, session-memory duplicate detection, record-count capacity, and
  known/unknown execution outcomes.
- Immutable discovered-tool catalog; offline runtime JSON Schema validators;
  unknown tool/argument/target rejection before approval through Relay.
- Controlled-child MCP initialize, discovery, bounded pagination, call forwarding,
  bounded framing, response correlation, deadlines and immediate-child cleanup.
- Opt-in Rust mock process with text/image fixtures, errors, malformed output,
  timeouts, disconnects, protocol-version mismatch and pagination failure modes.

24 integration tests pass in the Linux workspace on Rust 1.85.1. The initial
foundation commit's GitHub CI passed on Windows and Linux. That result does not
verify the new increment; check its workflow separately after push.

See [catalog and MCP](catalog-and-mcp.md) for schema restrictions and process limits.
The default executable is still an explicit nonfunctional placeholder.

## Outstanding before a usable prototype

- Result/error retention, request expiry/cancellation, execution owner and full
  disconnect lifecycle. The owner must consistently record uncertain outcomes.
- Broader reference/schema compatibility, catalog revision/change handling and
  hard validation-resource isolation before public exposure.
- Authentication, HTTP API, ingress byte/depth budgets and remote recovery contract.
- Real Windows/Studio startup and live tool/default-permission inventory.
- TUI wireframe review, ratatui implementation, palette decision and keybindings.
- YAML config, Windows descendant ownership, tunnel, download trust and updater.
- Windows runtime and Arena-to-tunnel-to-relay verification.

The official Roblox docs were checked on 2026-12-15 and describe the built-in MCP
entry point as `cmd.exe /c %LOCALAPPDATA%\\Roblox\\mcp.bat` on Windows:
https://create.roblox.com/docs/studio/mcp . No live Windows Studio test has been
performed. The adapter currently supports one exact MCP protocol version, not
verified against real Studio yet.

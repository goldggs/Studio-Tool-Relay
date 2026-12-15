# Development status

## This increment

Repository initialized; a small Phase 1 core foundation is implemented while Phase
0 feasibility work remains open. This does not mean Phase 0 or Phase 1 is complete.

Implemented: typed envelopes, policy lookup, immutable request records, exact local
approval/rejection notes, dispatch-time policy tightening, session-memory duplicate
checks, record-count capacity, and known/unknown outcome distinction. Ten automated
integration tests pass in the Linux workspace using Rust 1.85.1.

## Outstanding before a usable prototype

- Runtime MCP catalog/schema validator and mock MCP process.
- Result/error storage, request expiry/cancellation and full disconnect lifecycle.
- Byte/depth limits, authentication, HTTP endpoints and remote recovery contract.
- Real Windows/Studio startup and live tool permission inventory.
- TUI wireframe review, ratatui implementation, palette decision and keybindings.
- YAML config, process ownership, tunnel, download trust and updater implementation.
- Windows execution and Arena-to-tunnel-to-relay verification.

The official Roblox docs were checked on 2026-12-15 and describe the built-in MCP
entry point as `cmd.exe /c %LOCALAPPDATA%\\Roblox\\mcp.bat` on Windows:
https://create.roblox.com/docs/studio/mcp . No live Windows test has been performed.

CI is configured, not assumed to have passed remotely until its results are checked.

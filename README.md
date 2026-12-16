# Studio Tool Relay

Controlled remote access to Roblox Studio MCP.

A Windows-native Rust TUI for connecting a remote agent to local Studio through
an ephemeral Cloudflare tunnel, with tool permissions and exact-request approval.

**Status: early development. Not a usable relay or a security-reviewed release.**
The current executable only reports that the runtime is not implemented. It does
not open a listener, start Studio, download anything, or create a tunnel.

## Implemented

- Transport-independent request state machine and typed request envelopes.
- Allow / Ask / Deny policy foundation; unspecified tools default to Ask.
- Exact-request approval and rejection with an optional note.
- In-memory duplicate detection, changed-payload conflicts, and bounded record count.
- Dispatch-time policy checks and terminal uncertain-outcome state.
- Session-scoped catalog and runtime JSON Schema validation before approval.
- Bounded stdio MCP client and a synthetic subprocess test fixture.
- Local nonblocking execution owner with retained results and failure handling.
- Bounded YAML config, exact-name Balanced defaults and idle catalog/transport monitoring.
- Queue expiry/cancellation and conservative retirement of uncertain sessions.
- Automated core/catalog/process/lifecycle tests and CI configuration.

## Planned

Production Windows Studio integration, ratatui interface, configuration persistence,
authenticated HTTP access,
headless cloudflared, verified downloads, and prompted updates.

No session-wide approval grants. Broader permission changes belong in settings.
No conversational UI, shell prompt, or AI assistant inside the application.

## Development

Rust 1.89.0 is pinned for the current foundation. Windows is the application
target; the pure core can be tested on Linux as well.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
```

Phases 0 and 1 are complete under their documented exit criteria, including
Windows/Linux CI and deliberate live Studio/tunnel checks. Phase 2 has not started.
See [the evidence and limits](docs/evidence/phase-0-1.md).

See [AGENTS.md](AGENTS.md) for the agent documentation index,
[the current status](docs/status.md), and [the phase plan](docs/planning/PHASES.md).

## License

MIT. This project is independent of Roblox and Cloudflare.

## Guided Windows verification

A developer-only package verifies deliberate read-only Studio calls, an optional
screenshot, and a separate synthetic-only authenticated quick tunnel. It is not
the public relay app. See [the verification guide](docs/verification.md) for
consent, privacy, artifact contents and evidence requirements. Cloudflared is a
separate explicitly approved download; no Rust or Git is required for the package.

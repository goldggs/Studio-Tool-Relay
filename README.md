# Studio Tool Relay

Controlled remote access to Roblox Studio MCP.

A Windows-native Rust TUI for connecting a remote agent to local Studio through
an ephemeral Cloudflare tunnel, with tool permissions and exact-request approval.

**Status: early development. Not a usable relay or a security-reviewed release.**
The executable now has an explicitly labelled `--mock` ratatui interface. It does
not open a listener, start Studio, download anything, or create a tunnel.
See [mock operation and testing](docs/mock-testing.md).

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
- Focused exact-request review, optional rejection notes, separate policy drafts,
  bounded activity, keyboard help and deterministic / command picker.
- Validated YAML load/reload and atomic saves on a bounded configuration worker.
- Narrow/no-color/ASCII presentation and terminal restoration on return/panic.
- Automated core/catalog/process/lifecycle/UI/persistence tests and CI configuration.

## Planned

Production Windows Studio integration, authenticated HTTP access,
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
Windows/Linux CI and deliberate live Studio/tunnel checks. Phase 2 is implemented
and passes Windows/Linux CI; interactive Windows console verification remains pending.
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

# Development status

## Roadmap position

- **Phase 1: functional core exit criteria met, Windows/Linux CI passed.** See the evidence ledger and
  supported-profile limits. This is not a finished app or a security certification.
- **Phase 0: live Windows Studio verification passed; only the authenticated
  Arena/tunnel round-trip and teardown check remain.** The v2 package discovered
  47 tools and one Studio after 3 queries / 1104 ms, returned Edit state/hierarchy
  text and a verified JPEG. See [live evidence](evidence/windows-live-content-pass.md).
  The user approved the layout, initial keys and / action picker on 2026-12-15.
- Phase 2 TUI and later phases have not started.

Full evidence, failed probe details, reproduction commands and gate-by-gate status:
[evidence ledger](evidence/phase-0-1.md). Do not describe Phase 0 as passed until its
remaining external evidence is actually obtained.

## Current foundation

Validated bounded YAML and typed domain/config; strict catalog/argument validation;
exact approval/rejection notes; dispatch-time policy/expiry checks; bounded results
and deduplication; typed errors and uncertain outcomes; nonblocking local execution
owner; continuously monitored idle disconnect/catalog changes/floods; serialized
MCP calls; separate subprocess mock; exact-name Balanced defaults.

Rust 1.89.0 checks pass: formatting, Clippy, **70 Linux / 71 Windows integration
tests**, plus three Python helper tests. Readiness implementation 11324d6 passed
both CI jobs, including downloader verification and Windows process-job cleanup.
See [the package build evidence](evidence/verification-package-build.md).
Documentation-only evidence updates do not alter that tested implementation.

The second user-run Windows probe discovered 47 tools. Its schema-profile
rejection was isolated to a 292-key enum hitting our old 256-entry schema bound.
After separating schema/argument container budgets, the full returned catalog
passes offline validation. The subsequent v2 run also passed representative live
text/image checks; see [the live evidence](evidence/windows-live-content-pass.md).
See [the second-run evidence](evidence/windows-probe-second-run.md).
The default executable is still an explicit nonfunctional placeholder.

## Current contracts and next work

- [Requests](requests.md) and [execution](execution.md): lifecycle and recovery.
- [Catalog/MCP](catalog-and-mcp.md): supported dialects, offline profile and limits.
- [Configuration](configuration.md) and [permissions](permissions.md): actual defaults.
- [HTTP contract](api.md): Phase 4 design, not running endpoints.
- [UI baseline](ui-spec.md): user-approved layout, initial keys and / picker.
- [Dependency/trust choices](dependencies.md): maintained parser and artifact trust.

Next work is closing the external Phase 0 gates or explicitly agreeing to proceed
with them deferred, then the mock-backed ratatui prototype. Production integration,
HTTP authentication/rate limits, audit/disk persistence, process descendants, tunnel
runtime and updates remain later-phase implementation.

## Guided final-gate harness

The [Windows verification package](verification.md) now implements explicit Studio
read/screenshot consent and a separate synthetic-only tunnel with a pinned,
verified, explicitly approved cloudflared download. It owns a kill-on-close Windows
worker job, saves privacy-minimized summaries and supplies an Arena-side checker.
Three Python helper tests also pass locally. Live user text/image results have passed. Tunnel and teardown observations must
still be returned before Phase 0 closes.
Production default Client descendant ownership is unchanged by the harness job.


The returned content-test report contained studios=[] even with a saved place.
The next harness revision distinguishes MCP/schema discovery from live Studio
registration: bounded same-client enumeration polling, no empty-list target prompt,
numbered selection from actual IDs and explicit unavailable status. Its own CI/build passed; that does not establish successful live registration.


The registration-aware v2 user run succeeded: 3 enumeration queries over 1104 ms,
then state/hierarchy/screenshot calls all returned successful content. No further
Studio rerun or new package is needed for this gate. Use menu 2 for the remaining
synthetic tunnel test; never infer tunnel success from a hostname or local auth.

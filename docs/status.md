# Development status

## Roadmap position

- **Phase 1: functional core exit criteria met, Windows/Linux CI passed.** See the evidence ledger and
  supported-profile limits. This is not a finished app or a security certification.
- **Phase 0: code/design deliverables prepared; two gates remain open:** live
  Windows Studio content verification and a successful authenticated Arena/tunnel
  round trip. Live initialization/discovery passed; the saved 47-tool catalog
  passes offline validation after the enum-budget correction.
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

Current local checks on Rust 1.89.0 pass: formatting, Clippy and **70 Linux
integration tests**, plus three Python helper tests. The previous package's
implementation 36d38f5 passed Windows/Linux CI (67 Linux / 68 Windows tests),
including Windows PowerShell download verification and job termination. See
[that package's build evidence](evidence/verification-package-build.md).
The readiness revision needs its own Windows CI result (71 expected tests).

The second user-run Windows probe discovered 47 tools. Its schema-profile
rejection was isolated to a 292-key enum hitting our old 256-entry schema bound.
After separating schema/argument container budgets, the full returned catalog
passes offline validation. Live content execution remains unverified.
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
Three Python helper tests also pass locally. Actual user text/image, tunnel and
teardown observations still must be returned before the external gates close.
Production default Client descendant ownership is unchanged by the harness job.


The returned content-test report contained studios=[] even with a saved place.
The next harness revision distinguishes MCP/schema discovery from live Studio
registration: bounded same-client enumeration polling, no empty-list target prompt,
numbered selection from actual IDs and explicit unavailable status. Its CI/build
must be checked independently; it does not establish successful live registration.

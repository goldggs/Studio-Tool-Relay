# Development status

## Roadmap position

- **Phase 0 complete:** contracts, dependency/trust choices, Balanced policy,
  approved UI baseline, live Windows discovery/text/image checks, authenticated
  Arena-to-user temporary-tunnel round trip and post-stop endpoint check.
- **Phase 1 complete:** supported-profile local execution core and mock-backed
  functional exit criteria, with Windows/Linux CI passing at its recorded baseline.
- **Phase 2 built locally, verification not closed:** explicit `--mock` ratatui UI,
  full exact-request review, focused one-request decisions, separate settings,
  atomic YAML persistence and nonblocking configuration/event handling. Full
  Windows/Linux CI now passes; interactive Windows console review remains open.
- **Phases 3-6 not started:** no production Studio launcher, HTTP listener, tunnel,
  downloads or updater. No public app release or app-release workflow was added.

Phase 2 authorization was explicit: "Build it now." It does not authorize silently
starting the later production integration/exposure phases.

## Current verification

Rust 1.89.0 on Linux: formatting/Clippy with warnings denied, **111 integration
tests**, and **3 Python helper tests** pass. The new tests cover focused approval,
note confirmation, policy activation only after successful persistence, invalid
reloads, active cancellation/disconnect/timeout uncertainty, expiry under an open
overlay, unavailable results, full long-code access, terminal-control escaping,
Unicode/ASCII/no-color/narrow rendering, snapshots and CLI refusal behavior.

A real Linux PTY subprocess test verifies mock input -> note rejection -> policy
save -> quit, plus terminal attributes/alternate screen/paste restoration on normal
return, deliberate error return and panic. No raw panic payload is printed.

Implementation ed45775 is pushed. Initial CI passed Linux and Windows fmt/Clippy;
Windows settings tests caught path and sharing-race issues, corrected in 70dc9a6.
[Follow-up CI 49998834899](https://github.com/goldggs/Studio-Tool-Relay/actions/runs/49998834899)
passed **111 Linux / 111 Windows integration tests**, three Python tests per OS,
fmt/Clippy and the existing verification-package checks. Its Windows mock test
executable artifact was downloaded and its published ZIP digest/x64 PE checked.
**Pending:** an interactive Windows console smoke review. CI artifacts are internal
development tests, not a release job or product release. See [Phase 2 evidence](evidence/phase-2.md) and
[operation/testing](mock-testing.md).

## Implemented foundation

Bounded YAML/config validation; typed errors; offline schema validation; immutable
prepared calls and exact approval; separate balanced exact-name Allow/Ask/Deny;
rejection notes with no policy effects; live dispatch checks; deadlines and bounded
history/results; duplicate-safe submission; uncertainty and no blind replay;
serialized stdio MCP owner and idle transport/catalog-change observation. The UI
currently uses the synthetic adapter through the same Relay core, not a live
Studio Session. See [architecture](architecture.md).

Historical implementation 11324d6 passed 70 Linux / 71 Windows integration tests,
three Python tests, and verification-package checks. This is prior foundation
evidence, not Windows verification of the new Phase 2 code.

## Live evidence and limits

- [Phase 0/1 ledger](evidence/phase-0-1.md) and
  [Windows content test](evidence/windows-live-content-pass.md): 47 discovered
  tools, one Studio after 3 queries / 1104 ms, Edit state, hierarchy text and an
  explicitly consented JPEG independently matched/decoded locally.
- [Tunnel and teardown](evidence/tunnel-roundtrip.md): missing/wrong/correct auth
  returned 401/401/200 from Arena with exact marker on success. The user stopped
  the developer test; the old endpoint later returned 530 without the marker.
  This is endpoint unavailability, not independent enumeration of Windows processes.
- Raw user inputs, images, probe executables and both root tunnel JSONs were removed
  at the user's request. Retain the evidence summaries, not secret-bearing data.

Not all 47 tools have been executed. Atomic config visibility is not a power-loss
journal or hostile-filesystem/Windows ACL guarantee. Exact local review is not
redacted; activity admits only typed metadata. Request history is not persisted.
Forced termination cannot guarantee terminal cleanup. Windows interactive behavior
and real Studio process ownership remain explicit future checks.

## Current contracts

[Architecture](architecture.md), [requests](requests.md), [execution](execution.md),
[catalog/MCP](catalog-and-mcp.md), [configuration](configuration.md),
[permissions](permissions.md), [HTTP design](api.md), [UI baseline](ui-spec.md),
[dependencies/trust](dependencies.md), [phase plan](planning/PHASES.md).

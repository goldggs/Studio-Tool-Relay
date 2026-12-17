# Phase 2 implementation and verification

Date: 2026-12-15. **Implementation built locally; phase verification remains open.**
This records executed checks, not a product release or production Studio bridge.

## Implemented slice

- Ratatui/crossterm main screen, stable selection, narrow focus-selected layout,
  scoped keyboard actions, full immutable prepared-call review, exact one-request
  approval/rejection and optional explicitly confirmed agent-visible note.
- Separate Allow/Ask/Deny draft editor, simple YAML append/backspace/paste draft,
  validated manual reload, worker-owned bounded I/O and atomic save acknowledgement.
  Invalid drafts/reloads and failed saves do not replace active policy.
- Deterministic fixed / picker, help/status, bounded metadata-only activity,
  terminal-control/directional-control escaping, no-color/ASCII fallbacks.
- Explicit mock adapter reusing Relay validation, policy, approval, dispatch checks,
  expiry, completion/result retention and conservative retirement. No new bypass
  approval path, real Studio process, HTTP listener, tunnel or download.
- Bounded event batches with regular state polling. Rendering follows changes and
  a one-second idle/countdown refresh, not artificial progress. File I/O is off the
  terminal thread. RAII and a static-output panic hook restore terminal state.

## Executed locally

Pinned Rust 1.89.0, external Cargo/toolchain/target directories:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
python -m unittest discover -s tools -p 'test_*.py'
```

All pass: **111 Linux Rust integration tests** (70 existing plus 41 new) and
**3 existing Python helper tests**. New suites: settings 12, UI 25, CLI 3, PTY 1.
The Linux PTY integration test invokes Python with actual built binaries; it is
not included in the separate three helper-unit-test count.

[Mock review preview](mock-review.svg) is an SVG rendering of the actual portable
approval test buffer, not a live Windows console capture.

Portable snapshots in `tests/snapshots/`: idle, approval, note, permissions and
40-column narrow review. Queue countdown is normalized in snapshot comparison.
Other tests inspect long-code completion of scrolling, expiry, active cancellation,
disconnect/timeout, result-unavailable rendering, hostile controls, Unicode and
ASCII semantic JSON equivalence. Resizes include 100x30, 80x24, 40x18 and unusably
small frames. No-color asserts reset foreground/background for every cell.

The PTY subprocess checks normal return, deliberate loop-error return and panic:
restored termios attributes, alternate-screen exit, disabled bracketed paste and
absence of the deliberately secret-bearing panic payload. It also sends actual
keys through the CLI to create/review/reject with a note, save a separate policy
and quit. The small ASCII CSI cursor model is a test observation aid, not a
production terminal emulator. This is Linux evidence, not ConPTY/Windows evidence.

Regression checks caught and corrected during implementation:
- Empty configuration path being treated as a missing default file.
- Mock active cancellation incorrectly using the core's queued-only cancel API.
- Modified approval shortcuts (such as Ctrl+A) being interpreted as plain approval.
- Overlay paging direction/clamping and long-payload end-of-content accessibility.

## Outstanding checks

- Implementation ed45775 was pushed after fresh transient authentication. No PAT
  was persisted to source, environment files, remote URLs or commits.
- [Initial CI run 49997801977](https://github.com/goldggs/Studio-Tool-Relay/actions/runs/49997801977)
  passed Linux; Windows formatting/Clippy passed but settings tests caught Windows
  PATH_NOT_FOUND beneath a regular-file ancestor and transient access-denied during
  concurrent read/replace. Fix: verify missing-path ancestors, close the staged
  handle, retry sharing/access errors on the bounded file worker, and recheck the
  baseline before each replace attempt. A Windows exclusive-sharing test verifies
  failure leaves disk unchanged and succeeds only after the reader closes.
  Follow-up Windows/Linux verification is pending. No release workflow or release
  was added.
- Interactive Windows terminal review: keyboard parsing, Unicode/font contrast,
  narrow resize, normal/error/panic restoration. Linux PTY and portable snapshots
  do not substitute for this check. Do not label the phase closed yet.
- No real Studio execution, authenticated relay/tunnel runtime, updater, durable
  request/audit journal, forced-kill cleanup or hostile-filesystem isolation claim.

## Review references

- [Approved baseline](../ui-spec.md), [mock walkthrough](../mock-testing.md).
- [Configuration/atomic visibility limits](../configuration.md).
- [Dependency/lifecycle research](../dependencies.md).
- [Prior foundation evidence](phase-0-1.md), not new Windows proof.

# Phase 2 mock interface

This is an internal development interface, not a product release. It uses the real
catalog, validation, policy and request state machine with a timer-driven synthetic
Studio adapter. It never starts Studio, an HTTP listener, cloudflared or a download.
No network credential is needed. Production Studio integration belongs to Phase 3.

## Start

From source:

```sh
cargo run --locked --bin studio-tool-relay -- --mock
```

The existing Windows/Linux CI includes a Windows-only development test artifact
named `phase2-mock-verification-windows-x64`. This is not a GitHub Release and is
not a production build. Once that CI run passes, its artifact contains
`target/debug/studio-tool-relay.exe` and this guide. Extract it and open a terminal
in the executable's directory. No Rust or Git installation is required to run it:

```powershell
.\studio-tool-relay.exe --mock
```

Use `--config PATH` for an explicit YAML file, `--ascii` for ASCII-only presentation,
and `--no-color` for uncolored output. The presence of `NO_COLOR` also disables
color. `--help` works without a terminal; the TUI refuses redirected input/output
instead of hanging. Running without `--mock` refuses to start an unfinished relay.

Default YAML location on Windows: `%LOCALAPPDATA%\StudioToolRelay\config.yaml`.
The Linux development harness uses `$HOME/.config/StudioToolRelay/config.yaml`.
A missing file uses Balanced defaults in memory; it is only created on explicit
save. An invalid/unreadable file blocks the mock workflow until corrected and
successfully reloaded. Press `L` to reload or `e` to open a recovery draft.

## Walk through

1. Press `n`, select **Edit**, then Enter. The selected request never changes merely
   because another request arrives. Read scenarios default to Allow, others Ask;
   saved exact-name overrides take precedence over these defaults.
2. Enter focuses review, **never approval**. Scroll the entire immutable prepared
   JSON call using arrows/j/k or PgUp/PgDn. Tool, target and arguments are included.
   JSON display escaping, including ASCII Unicode escapes, preserves its meaning.
3. With review focused, `a` approves once, `r` rejects without a note, `R` opens an
   optional agent-visible rejection note. Type, then Tab/Enter to focus **Reject**,
   then Enter to confirm. Esc abandons the draft without resolving the request.
   No approval flow grants future requests permission.
4. `p` opens separate permission settings. Arrows/j/k select a discovered mock
   tool. `1` Allow, `2` Ask, `3` Deny stage a draft. `s` validates and atomically
   saves; only a successful save activates the new policy. Esc discards the draft.
   Existing exact approval never overrides a later Deny at dispatch.
5. `e` opens a simple YAML append/backspace/paste draft; Ctrl+S validates and saves.
   For general cursor editing, use an external editor on the file and then `L`.
   Invalid drafts/reloads retain active policy and actionable recovery information.
   Limits and MCP timeout changes apply only after restarting the session; policy
   changes apply to the current session after successful save/reload.
6. Try **Long code**, **Oversized result**, and **Slow call** scenarios. Oversized
   results become known Completed/ResultUnavailable, not a successful replay.
   Slow calls run for 60 simulated seconds or the configured execution timeout,
   whichever occurs first. Timeout retires the session with outcome unknown.
7. `c` in review opens explicit cancellation confirmation (`y`/Esc). Queued work
   cancels before dispatch. Executing work has unknown effects, retires the session
   and fails queued work without replay. `D` explicitly disconnects the mock.
   Restart for a fresh session; old IDs/results are in-memory only.
8. To see expiry, use `limits: {queue_seconds: 1}` in a fresh config/session and
   leave an Ask request pending. Opening a note/settings overlay does not pause it.
9. `/` filters the fixed status/permissions/logs/help/quit menu. Enter selects the
   typed action; unrecognized text never becomes a command or conversation.
10. Tab cycles Requests/Review/Activity. Esc closes one overlay or returns review
    to the request list, never approves or quits. `?` opens help. `q` or Ctrl+C
    outside an overlay requests quit; active work or pending config I/O requires
    `y` confirmation. An in-flight save may already commit even if quitting.

At widths below 80, Requests and Review share one region according to focus. Below
40 columns or 14 rows, show a resize notice without losing state. PgUp/PgDn scroll
overlay content; in editors the initial viewport follows the end of the draft.
The last status/error message is accessible in full through `/` -> status.

Activity is a 128-entry, in-memory, typed event ring. It never accepts raw tool,
argument, rejection-note, config, path, bearer-token or upstream diagnostic text.
Exact local review intentionally shows the request/result, including sensitive
values if supplied; it is not a redacted audit log. Terminal controls and invisible
direction/format controls are escaped for display only. The terminal is not a
sandbox for the tool itself.

## Verification boundary

See [Phase 2 evidence](evidence/phase-2.md) for executed checks and outstanding
Windows checks. Portable buffer snapshots are in `tests/snapshots/`; they are not
screenshots of a Windows console. Linux PTY tests exercise actual input, note
rejection, policy save, normal quit, error return and panic restoration. Windows
console key/font/resize/restoration still needs an interactive Windows smoke test.
No public release, real Studio execution, tunnel exposure or crash-safe request
journal is implied.

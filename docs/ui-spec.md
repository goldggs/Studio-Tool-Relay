# Terminal layout and interaction baseline

**Baseline approved by the user on 2026-12-15**, including the initial keys and
thin / action picker. The Phase 2 mock TUI now implements this baseline; see
[mock operation](mock-testing.md) and [verification](evidence/phase-2.md).

## Main view, conceptual 100 columns

```text
 Studio Tool Relay                         Studio connected  •  Relay local only
 ──────────────────────────────────────────────────────────────────────────────
 Requests (3)                 │ Request r-014                      Approval 24s
 ▸ r-014  multi_edit     Ask   │ Tool    multi_edit
   r-013  script_read    ✓     │ Target  Test place / studio-1
   r-012  execute_luau   ×     │ Policy  Ask
                              │
                              │ Arguments / code preview
                              │ [scrollable exact prepared payload]
                              │
                              │ a Approve   r Reject   R Reject with note
 ──────────────────────────────────────────────────────────────────────────────
 Activity
 14:32:10  ✓ script_read completed
 14:32:12  • multi_edit awaiting approval
 ──────────────────────────────────────────────────────────────────────────────
 Tab Focus   Enter Inspect   p Permissions   / Commands   ? Help   q Quit
```

IDs/places are illustrative. No chat transcript, persona, conversational responses,
typing effect, shell prompt, or natural-language interpretation.

## Accepted initial interactions

- Arrows and optional j/k navigate, Tab changes focus. New arrivals never move the
  user's selection. Enter inspects; it never approves by default.
- Approval keys work only in focused review, never in another panel or while typing.
  Keep immutable identity/tool/target/payload visible and scrollable. A clipped
  preview cannot substitute for access to the full payload.
- a approves once; r rejects once; R opens optional note entry with explicit
  Reject/Cancel controls. No always-allow or session-grant action in approval.
- Esc closes one overlay or abandons a draft note, never approves or quits. Closing
  review leaves its request pending until rejection or expiry.
- p opens separate permission settings. Clearly distinguish live edits, drafts and
  persisted YAML; invalid drafts never replace active policy.
- / is a thin action picker for status, permissions, logs, help and
  quit. Same typed actions as shortcuts; no replies or transcript. It can be omitted
  later by an explicit design revision without changing the core.
- q requests shutdown, with an explicit active-work warning. Shutdown does not
  guarantee Studio rolled back or stopped an already-received action.

## Visual system

One focus accent, neutral required text, green completion, amber approval/uncertainty,
red refusal/error. Every color has a label/symbol. Small Unicode vocabulary:
▸, ✓, ×, •. No emoji clutter or patched icon font. Support no-color/ASCII fallback
and terminal-theme contrast instead of assuming a dark background.

Quiet idle state, compact genuine progress during work, no fake activity. Keep
logical regions stable; stack or focus one region in narrow terminals. At unusably
small sizes show a resize notice without losing state. Required labels/code/errors
must not silently clip. Sanitize terminal controls at rendering time without
changing the actual stored/approved/forwarded payload.

Phase 2 snapshot/review states: idle, approval, long code, note input, settings,
expiry, active cancellation, unavailable result, disconnect, narrow/no-color/ASCII,
Unicode paths and malicious terminal control text.

## Implementation details

The mock uses compact request IDs/state labels in its list; the focused review
contains full tool/target/arguments and the request ID remains in its border while
scrolling. The minimum usable viewport is 40 x 14; smaller sizes retain state and
show a resize notice. Below 80 columns, Requests/Review share a focus-selected
region. No-color retains all labels; ASCII escapes JSON Unicode with valid JSON
surrogate pairs, preserving meaning. PgUp/PgDn access full overlay content too.

Additional mock/runtime keys: n scenarios, D disconnect, c confirmed cancellation,
e YAML append/backspace/paste draft, L reload. Separate settings use 1/2/3 for
Allow/Ask/Deny and s for validated atomic save; Ctrl+S saves YAML drafts. Modified
approval keys (Ctrl/Alt/Super) and actions behind overlays do nothing. Terminal
activity contains metadata-only typed events, not redacted guesses at arbitrary
upstream prose. Exact local review intentionally includes original sensitive values.

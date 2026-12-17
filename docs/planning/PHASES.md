# Studio Tool Relay: implementation phases

Status: Phases 0 and 1 complete under their documented exit criteria. Implementation 11324d6 passed Windows/Linux CI; live Windows discovery/text/image, authenticated Arena/tunnel round trip and controlled-stop endpoint checks passed. Phase 2 is implemented and passes Windows/Linux CI; interactive Windows console
verification remains pending. See ../evidence/phase-2.md and ../evidence/phase-0-1.md.

## Working rules

- Windows-only Rust application, ratatui TUI, one executable, one local session.
- Build a small working vertical slice before expanding UI and distribution.
- Security checks and tests belong in every phase. A working prototype is not a security-reviewed release.
- Documentation describes implemented behavior. Mark planned features explicitly.
- Each phase ends with verifiable acceptance checks and a review before expanding scope.
- Keep module interfaces small. No arbitrary crate-count or changed-file quota.

## Phase 0: contracts and feasibility

Deliverables:
- Initial repository structure, MIT license, contribution entry point, and agent-doc index.
- Confirm current official Studio MCP startup, handshake, tool discovery, schema dialects, and content types on Windows.
- Prove Arena sandbox can make authenticated HTTPS requests through a temporary tunnel to a disposable test endpoint. No live Studio writes exposed during the probe.
- Define the HTTP contract, errors, request lifecycle, bounded retention, idempotency behavior, and restart/disconnect semantics.
- Agree one main-screen and exact-request approval layout. Decide slash palette inclusion and initial bindings.
- Map current tools to Balanced defaults. Unknown/new tools cannot silently auto-run; conservative proposed fallback is Ask.
- Select maintained dependencies based on actual needs, including input-schema validation and download verification.

Exit: recorded feasibility results, bounded architecture, API examples, policy table, and UI wireframe. Identify blockers before building the full product.

## Phase 1: local execution core with a mock Studio

Deliverables:
- Validated config/domain types, typed errors, bounded work queues, serialized MCP ownership, and lifecycle model.
- Mock MCP process supporting discovery, calls, representative schemas, text/images, slow calls, errors, disconnects, and malformed responses.
- Runtime input validation and precise field-level errors before approval or dispatch. No automatic name substitution or ambiguous target selection.
- Policy engine with Allow/Ask/Deny; approval binds to one immutable request and resolved Studio target.
- Reject with optional note; no side effect on permissions and no bundled session approvals.
- Request IDs, duplicate-safe submission, status/results lookup, bounded retention, explicit outcome_unknown state, and conservative post-restart semantics. No exactly-once guarantee across crashes without a proven mechanism.

Exit: automated tests prove invalid/denied requests never dispatch, altered payloads cannot reuse approval, and duplicate submissions do not execute twice within the supported retention/session contract.

## Phase 2: usable local TUI

Current: implemented against an explicitly labelled mock adapter. Full Windows/
Linux CI 49998834899 passes on fix 70dc9a6. Interactive Windows console smoke
verification is not yet recorded.
Do not call the phase closed until the outstanding checks are reviewed. See
[Phase 2 evidence](../evidence/phase-2.md).

Deliverables:
- Calm, compact fixed navigation inspired by Helix/gitui, with conventional status and actionable errors. No chat or conversational output.
- Connection state, request activity, pending-request review, code/argument previews, Approve, Reject, and optional rejection note.
- YAML settings plus explicit in-app policy edits, validated and saved atomically. Invalid reloads do not silently loosen policy.
- Responsive input/render loop, safe terminal restoration, bounded logs, secret redaction, and terminal-control sanitization.
- Help and keyboard navigation. A thin slash palette only if approved; it invokes the same typed actions as shortcuts.

Exit: a user can operate the complete mock workflow, inspect exactly what is approved, reject with a note, and change policy separately. Resize/narrow/no-color and failure-state checks pass.

## Phase 3: real Roblox Studio integration

Deliverables:
- Spawn and own the official built-in Studio MCP entry point on Windows, with handshake, version negotiation, stderr capture, and process cleanup.
- Use live tool discovery and schemas as the source of truth. Resolve Studio targets explicitly; auto-resolve only when unambiguous.
- Preserve tool errors and supported content types, including images. Bounded output with explicit truncation or supported retrieval, not silent data loss.
- Handle Studio closure, schema changes, playtests, slow generation, disconnects, and uncertain write outcomes.
- Integration matrix covering discovery/read, script edit, Luau execution, generation/assets, place operations, and playtest/input. Resource-consuming or externally consequential tests require deliberate consent and suitable test places.

Exit: representative real workflows succeed locally; each discovered capability has an accounted-for forwarding/content/permission path. No claim that every tool was tested unless it was.

## Phase 4: secured remote relay

Deliverables:
- Loopback-only HTTP listener, high-entropy token, constant-time authentication, authenticated discovery/call/status routes, and no permissive CORS.
- Bound request sizes, parsing/validation effort, queue depth, concurrency, result retention, timeouts, and unauthenticated traffic. Generic unauthenticated responses; useful bounded authenticated errors.
- Spawn cloudflared headlessly, capture the ephemeral URL, track liveness, and terminate owned child processes reliably.
- Copyable Arena connection guide with authentication, discovery, schema lookup, request tracking, and denial handling. Never put tokens into URLs or ordinary logs.
- End-to-end remote tests for reads, approvals, rejection notes, image results, dropped responses, and reconnects.

Exit: Arena can complete the authenticated round trip without bypassing policy or duplicating a write after response loss. Public exposure only during deliberate tests until security verification is complete.

## Phase 5: Windows distribution and updates

Deliverables:
- Standalone application executable, single-instance enforcement, per-user app data and appropriate ACLs, safe config/audit storage, and child-process Job Object ownership.
- Missing-cloudflared prompt and verified download from an explicitly trusted source. Define checksum/signature trust and safe extraction/replacement rules before implementing downloads.
- GitHub Release update check and explicit install prompt, with bounded networking, artifact verification, safe Windows executable replacement, failure recovery, and no silent installation.
- Clean-machine first-run, offline, failed-download, interrupted-update, shutdown, and antivirus/unsigned-executable documentation.

Exit: a Windows user can launch one executable, complete setup without a second terminal, connect, shut down cleanly, and recover from failed updates. Test on Windows, not only a cross-compiler.

## Phase 6: security, documentation, and release candidate

Deliverables:
- Red-team and blue-team review across auth abuse, malformed/oversized payloads, schema attacks, queue flooding, approval races, prompt injection, terminal escape injection, token leaks, malicious downloads, and uncertain execution.
- Regression tests for findings, dependency/license review, secret scanning, formatting/lint/test gates, and release checks.
- Honest threat model and SECURITY.md documenting Cloudflare trust, bearer-token consequences, local-user/admin limits, and dangerous Studio capabilities. The bridge is not a sandbox for approved Luau.
- Completed agent wiki: repository map, setup, contracts, extension recipes, policy invariants, test commands, troubleshooting, known limits, runtime-agent guide, and concise root AGENTS.md index.
- Final UI/copy consistency and accessibility review, verified examples, release notes, and versioned release artifacts.

Exit: critical/high findings resolved or release blocked; remaining risks documented; docs and commands match the release; clean Windows and Arena end-to-end checks pass. Describe testing performed without claiming an independent audit or absolute security.

## Release gate

The user explicitly chose to complete the roadmap and test/harden/tune the app
before the stable standalone .exe release. Intermediate milestones below are
internal development milestones, not a public alpha/prerelease schedule. Earlier
suggestions of publishing releases at Phases 2-4 are superseded. Developer test
executables/artifacts are not product releases. Do not implement automated app
release packaging/publishing workflows yet; introduce them after readiness review
and an explicit release decision. Normal CI/test artifacts remain permitted, and
docs-only pushes/PRs skip full CI using the existing filters.

## Milestones

- End of Phase 2: interactive local prototype using a mock Studio.
- End of Phase 3: useful local Studio tool.
- End of Phase 4: functioning remote prototype for controlled testing.
- End of Phase 6: release candidate, subject to review.

Documentation and security are continuous workstreams. Phase 6 completes and verifies them; it does not introduce them for the first time.

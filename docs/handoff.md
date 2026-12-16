# Continuation checkpoint

Read this after a context cutoff, then follow the repository's AGENTS.md index.
This is current working state, not a replacement for the design/contracts or a
claim that future phases are implemented. Update this checkpoint when the working
state or a user decision changes, especially before pausing a substantial task.

## Current task and authorization

- Project: Studio Tool Relay, https://github.com/goldggs/Studio-Tool-Relay .
- User authorized completion of Phases 0 and 1. Both are now complete under their
  documented exit criteria. Phase 2 has NOT started or received a new go-ahead.
- Latest question asks what Phase 2 covers; it is discussion, not authorization
  to implement it yet. Keep design/phase tracking reliable across context cutoffs.
- User explicitly decided to finish the roadmap, test, harden and tune the app
  before a stable standalone .exe release. No public alpha/prerelease is assumed;
  earlier intermediate-release suggestions are superseded. Development-only
  executables may be used for deliberate tests, not presented as product releases.
- Do not add automated application packaging/publishing release workflows yet.
  Add them after readiness review and an explicit release decision. Existing CI
  verification/test-artifact workflows remain, with docs-only pushes skipped.

## Read before resuming work

1. This file and ../AGENTS.md.
2. planning/PHASES.md and status.md for implemented versus planned scope.
3. planning/DESIGN.md for the original design intent and its supersession notice.
4. ui-spec.md, permissions.md, architecture.md and task-relevant contracts.
5. evidence/phase-0-1.md for actual acceptance evidence.

Current versioned docs override superseded brainstorming. If a decision conflicts
or is unclear, ask the user rather than inventing an approval or reverting silently.
Workspace roblox-mcp-bridge files are recovery pointers, not a second active plan.

## Product decisions that must survive a cutoff

- MIT open source, Windows-only native Rust, ratatui TUI. No GUI or chat UI.
- All official Studio capabilities via live discovery/schema validation; one local
  session, serialized execution, exact explicit Studio targets.
- Arena HTTPS -> ephemeral cloudflared quick tunnel -> authenticated loopback
  relay -> official Studio stdio MCP. No Cloudflare login/named tunnel.
- One application executable/terminal owns processes. cloudflared is external;
  prompt before a verified download. Prompt before installing bridge updates.
- YAML app configuration/policy, necessary JSON contracts. Both manual and in-app
  configuration editing; persistence/atomic save is not implemented yet.
- Balanced exact-name defaults. Unknown/new tools Ask, nonexistent tools fail
  validation. No fuzzy name/argument corrections or silently dropped properties.
- Approve one immutable request/payload/target. No session/always-allow grants in
  approval flow; broader changes belong in separate permission settings.
- Reject with an optional note returned to the agent; notes never alter policy.
- The user approved the ui-spec.md layout, initial bindings and small / action
  picker. It is deterministic menu navigation, not conversation.
- Visual direction: Helix/gitui, calm-to-dense, restrained color/Unicode with clear
  labels and recovery. No AI personality, conversational app copy or em dashes.
- Keep strongly typed modules, concrete dependency justification and bounded work.
  Do not scatter an ordinary feature across the codebase without necessity.
- Research current official behavior and TUI principles during relevant work.
- Maintain the agent wiki and document tested behavior versus remaining limits.

## Verified baseline

Implementation 11324d6 passed Rust 1.89.0 formatting/Clippy and 70 Linux / 71 Windows
integration tests, plus three Python helper tests. See evidence records for CI
links and package hashes. Later closure/documentation changes did not alter that
implementation. Workflow-only commit 8e5f267 adds docs-only skip filters and manual
workflow_dispatch; code/workflow/mixed changes still run CI.

- YAML parsing, config/domain/error validation, catalog/offline schema validation,
  exact approval/policy and bounded request lifecycle/results/deduplication exist.
- MCP ownership, separate reader/writer, idle fault/catalog-change handling,
  subprocess mocks and conservative uncertain outcomes exist.
- Real user Windows run discovered 47 tools. A 292-key enum revealed the original
  shared schema/argument bound bug; schema containers now cap at 1024 while agent
  argument containers remain at 256. All 47 returned schemas validated locally.
- Readiness-aware harness found one Studio after 3 queries / 1104 ms, then read
  Edit state/hierarchy and captured an explicitly consented JPEG. Its base64,
  bytes/hash and JPEG decoding were verified locally. No live writes tested.
- Arena independently reached the user-hosted synthetic tunnel: missing/wrong/
  correct auth yielded 401/401/200, with exact per-run marker on correct auth.
  Initial DNS failure cleared on later checks; printing a hostname was not counted.
- User stopped the tunnel; report said user_stopped, error file was empty, old
  endpoint then returned HTTP 530 without marker. This establishes endpoint
  unavailability, not independent enumeration of every Windows process.
- Verification package Job Object ownership is developer harness plumbing, NOT
  completed production launcher, tunnel runtime or security certification.

The default application remains a nonfunctional placeholder. No TUI, production
HTTP server/auth/rate limiting, updater or complete Studio forwarding integration
is claimed. Only representative live reads/screenshot were executed, not all tools.

## User workflow preferences

- Do not run full CI for docs/Markdown/license-only pushes or PRs. The workflow now
  uses paths-ignore for docs/**, **/*.md and LICENSE. Mixed/code/workflow changes
  still run, and manual dispatch is available. Do not use skip-ci on actual code.
- User prefers prebuilt Windows verification executables rather than installing
  Rust/Git. Do not require repeated discovery runs when a saved report suffices.
- Keep toolchains/build caches outside the saved workspace; user explicitly
  requested cleanup. Do not recreate large hidden Rust homes under /home/user.
- User requested deletion of downloads/, uploads/ and both root tunnel-report JSON
  files. That cleanup is complete. No raw uploads, executable ZIPs, connection
  files or test screenshots remain in this workspace. Do not claim they exist.
- No token, URL/nonce, private Studio identity/content or screenshot is committed.
  Evidence contains only minimized metadata. Never add credentials to this file.

## Environment, checks and next step

For Arena's current sandbox only, source /home/user/.cargo/env before Rust work.
It exports CARGO_HOME/RUSTUP_HOME under /var/tmp/studio-tool-relay-rust and builds
under /var/tmp/studio-tool-relay-target. /var/tmp is temporary and can disappear;
reinstall there if needed, not inside the workspace. These are not Windows product
paths. Environment exports do not carry across separate tool calls automatically.

```sh
. /home/user/.cargo/env
cargo fmt --all -- --check
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
python -m unittest discover -s tools -p 'test_*.py'
```

Inspect git status/diff before edits. Do not assume an old CI result validates a
new code commit. Next implementation phase, when authorized: approved mock-backed
ratatui workflow, exact review/rejection notes, separate policy editing, validated
atomic YAML persistence and resize/no-color/terminal-safety tests. Do not skip to
public exposure or publish a release without a deliberate decision.

# Agent entry point

Read this index before changing Studio Tool Relay. This is conventional developer
infrastructure, not a conversational application.

## Required context recovery

After a fresh or compacted context, read docs/handoff.md, docs/status.md,
docs/planning/PHASES.md and the current-authority section of docs/planning/DESIGN.md
before implementation, then the task-relevant contracts. Do not rely on chat
memory, the old workspace folder, or historical notebook status claims alone.
Maintain the handoff/status/phase tracking when decisions, verification or working
state change. Record unfinished work honestly and do not infer authorization for
the next phase. Docs-only pushes/PRs should skip full CI using the existing filters.


1. [Continuation checkpoint](docs/handoff.md): current state, decisions, cleanup and authorization.
2. [Status](docs/status.md) and [phase evidence](docs/evidence/phase-0-1.md): implementations versus remaining gates.
3. [Guided Phase 0 verification](docs/verification.md): consent, package, synthetic tunnel and evidence collection.
4. [Architecture](docs/architecture.md): module map and extension boundaries.
5. [Requests](docs/requests.md) and [execution](docs/execution.md): lifecycle, retention, cancellation.
6. [Catalog/MCP](docs/catalog-and-mcp.md): discovery, offline validation profile, framing.
7. [Configuration](docs/configuration.md) and [permissions](docs/permissions.md): validated YAML and exact defaults.
8. [HTTP contract](docs/api.md): future routes, authentication and recovery semantics.
9. [UI baseline](docs/ui-spec.md): user-approved layout/keys/palette and implemented mock details.
10. [Mock operation](docs/mock-testing.md) and [Phase 2 evidence](docs/evidence/phase-2.md).
11. [Dependencies/trust](docs/dependencies.md) and [security](SECURITY.md): limits, downloads, residual risks.
12. [Contributing](CONTRIBUTING.md): checks and change expectations.
13. [Phase plan](docs/planning/PHASES.md) and [historical notebook](docs/planning/DESIGN.md): context.

## Non-negotiable rules

- Approval applies to one immutable request, including tool, arguments, and target.
- Rejection notes do not change permission settings or approve revised work.
- Do not automatically correct tool names or parameters and execute the correction.
- Validation comes before approval. Authorization is checked again before dispatch.
- Never infer that a timed-out write did not execute. Never blindly replay it.
- Keep credentials out of source, fixtures, logs, command URLs, and documentation.
- No conversational output or em dashes in authored app copy. Use color and Unicode
  intentionally when the TUI is built; no icon-font requirement or decorative noise.
- Keep changes modular. Do not add abstractions or dependencies without a concrete need.
- Keep docs accurate: never present planned features or unperformed tests as complete.

The historical design contains superseded proposals. Later explicit user decisions
and the current contract/status documents take precedence. If they conflict, surface
and resolve the conflict rather than silently choosing a permissive interpretation.

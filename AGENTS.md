# Agent entry point

Read this index before changing Studio Tool Relay. This is conventional developer
infrastructure, not a conversational application.

1. [Status](docs/status.md) and [phase evidence](docs/evidence/phase-0-1.md): implementations versus remaining gates.
2. [Guided Phase 0 verification](docs/verification.md): consent, package, synthetic tunnel and evidence collection.
3. [Architecture](docs/architecture.md): module map and extension boundaries.
4. [Requests](docs/requests.md) and [execution](docs/execution.md): lifecycle, retention, cancellation.
5. [Catalog/MCP](docs/catalog-and-mcp.md): discovery, offline validation profile, framing.
6. [Configuration](docs/configuration.md) and [permissions](docs/permissions.md): validated YAML and exact defaults.
7. [HTTP contract](docs/api.md): future routes, authentication and recovery semantics.
8. [UI baseline](docs/ui-spec.md): user-approved layout/keys/palette, not an implemented TUI.
9. [Dependencies/trust](docs/dependencies.md) and [security](SECURITY.md): limits, downloads, residual risks.
10. [Contributing](CONTRIBUTING.md): checks and change expectations.
11. [Phase plan](docs/planning/PHASES.md) and [historical notebook](docs/planning/DESIGN.md): context.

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

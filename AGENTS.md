# Agent entry point

Read this index before changing Studio Tool Relay. This is conventional developer
infrastructure, not a conversational application.

1. [Current status and blockers](docs/status.md): implemented versus planned.
2. [Architecture and extension map](docs/architecture.md): ownership and boundaries.
3. [Request contract](docs/requests.md): lifecycle, approval, deduplication, limits.
4. [Execution owner](docs/execution.md): nonblocking calls, result recovery and cancellation.
5. [Catalog and MCP contract](docs/catalog-and-mcp.md): validation profile and process limits.
6. [Security policy](SECURITY.md): threat boundaries and reporting.
7. [Contributing](CONTRIBUTING.md): verified local checks and change expectations.
8. [Phase plan](docs/planning/PHASES.md): intended delivery sequence.
9. [Historical design notes](docs/planning/DESIGN.md): context, not a runtime contract.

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

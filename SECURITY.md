# Security

## Development status

This is an incomplete foundation. Do not expose it as a public service or use it
as a security boundary. No network listener, tunnel, token auth, production Studio
launcher, or updater is implemented yet. A controlled-child MCP adapter exists for
subprocess tests. No independent audit has been performed.

## Intended boundaries

The intended flow is remote agent -> ephemeral HTTPS tunnel -> authenticated
loopback relay -> policy/approval -> local Studio MCP. A random tunnel URL is not
a credential. Cloudflare terminates the public tunnel's TLS and is part of the
trust model. Authentication and local approval remain required.

Approved Luau execution is powerful. This bridge is not a sandbox for scripts and
cannot make approved code safe. Local administrators and compromised user accounts
are outside the proposed protection boundary. Tool output and place contents must
be treated as untrusted data, not instructions.

## Current core guarantees and limits

The single-owner request store freezes each submitted payload, checks exact-ID
conflicts, prevents a second dispatch, retains denied/rejected records, and refuses
new IDs when full. It is memory-only. Restart loses that history. The execution
owner now retains bounded results and handles queued cancellation/expiry and
in-flight uncertainty. Tests execute only a synthetic MCP process, not real Studio.
The raw store does not validate tool schemas. The Relay/catalog adapter does
validate inputs before storage; see docs/catalog-and-mcp.md for restrictions.
Neither layer authenticates callers or prevents a caller from creating a new ID
for a repeated operation. These limits must not be described as global exactly-once
execution.

## Reporting

Do not put tokens or exploit details in public issues. Use GitHub's private
vulnerability reporting if enabled for this repository. If it is unavailable,
request a private reporting channel without publishing sensitive details.

Before a public relay release: review auth, resource limits, schema handling,
approval races, terminal escape injection, download integrity, process ownership,
uncertain outcomes, log redaction, and dependency advisories. See the phase plan.

## Cancellation and retention

Cancelling active work retires the transport and records OutcomeUnknown. It is not
proof that Studio stopped processing or rolled anything back. Queued requests are
failed without dispatch and existing terminal records cannot be overwritten by a
late result. The future event loop must poll execution/expiry regularly.

Result budgets are serialized-byte limits, not a heap sandbox. If retention fails,
a Completed/ResultUnavailable marker preserves deduplication; never repeat a write
to recover missing output. There is no durable record or cross-restart guarantee.

# Development status

## Roadmap position

- **Phase 0 complete:** contracts, dependency/trust choices, Balanced tool policy,
  approved UI baseline, live Windows discovery/text/image verification, and an
  authenticated Arena-to-user temporary-tunnel round trip with post-stop check.
- **Phase 1 complete:** supported-profile local execution core and mock-backed
  functional exit criteria, with Windows/Linux CI passing.
- **Phase 2 and later have not started.** The product executable remains a
  nonfunctional placeholder; the verification package is a developer harness.

Closure evidence and scope: [Phase 0/1 ledger](evidence/phase-0-1.md).
This is not a finished relay, production security certification or proof that
all 47 Studio tools have been executed.

## Verified foundation

Bounded YAML/config validation; typed domain/errors; offline schema and argument
validation; exact immutable approval and optional rejection notes; live policy/
expiry checks; bounded identities/results; duplicate-safe dispatch; uncertain
outcomes and conservative restart semantics; serialized MCP ownership; idle
transport/catalog-change observation; separate subprocess mock; exact-name
Balanced defaults with unknown tools Ask.

Rust 1.89.0 formatting/Clippy, **70 Linux / 71 Windows integration tests** and three
Python tests pass on implementation 11324d6. Its
[CI/build record](evidence/verification-package-build.md) includes downloader
verification, Windows Job Object termination, source/hash-verified packaging.
Later documentation-only evidence updates do not change the tested code.

## Live evidence

- [Windows content test](evidence/windows-live-content-pass.md): 47 tools, one
  Studio after 3 queries / 1104 ms, Edit state and shallow hierarchy text, an
  explicitly consented JPEG independently matched/decoded locally.
- [Tunnel and teardown](evidence/tunnel-roundtrip.md): missing/wrong/correct auth
  returned 401/401/200 from Arena; correct auth returned the exact per-run marker.
  The user stopped the test, the returned error file was empty, and the old
  endpoint then returned HTTP 530 without the marker.
- A remote HTTP failure proves endpoint unavailability, not independent inspection
  of every Windows process. Controlled stop reporting and automated Job Object
  tests support the developer harness; production lifecycle hardening remains later.
- Initial schema-budget and registration-readiness defects were corrected and
  regression-tested. Historical failed probes remain documented, not rewritten
  into successes. Initial DNS failure resolved before the successful HTTPS test.

No raw user responses, images, Studio identity, connection URL, bearer token or
nonce are committed. The local uploads remain private workspace inputs.

## Next: Phase 2, not started

Implement the approved ratatui interface against the mock backend: activity,
connection state, exact focused approval review, rejection notes, separate policy
settings, validated atomic YAML persistence, help and the approved / action picker.
Check resize/narrow/no-color behavior, untrusted terminal text and terminal cleanup.
Phase 0/1 closure does not authorize silently skipping to public Studio exposure.

Production Studio launcher/descendant ownership, full capability/content coverage,
HTTP/auth/rate limits, audit persistence, tunnel runtime, signed updates and release
hardening remain in Phases 3-6. A harness implementing a narrow test is not the
corresponding finished production feature.

## Contracts and documentation

- [Architecture](architecture.md), [requests](requests.md), [execution](execution.md).
- [Catalog/MCP](catalog-and-mcp.md), [configuration](configuration.md), [permissions](permissions.md).
- [HTTP contract](api.md): design only; no running production endpoints.
- [Approved UI baseline](ui-spec.md), [dependency/trust choices](dependencies.md).
- [Guided verification](verification.md): consent, privacy and reproduction.
- [Full phase plan](planning/PHASES.md).

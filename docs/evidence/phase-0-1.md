# Phase 0 and 1 evidence ledger

Recorded 2026-12-15. Evidence distinguishes implementations, documentation, probes,
and approvals; a written checklist is not proof that a live system worked.

## Phase 0: contracts and feasibility

| Gate | Status | Evidence / remaining action |
| --- | --- | --- |
| Repository, MIT, contributor/agent entry points | Complete | Root files, committed history |
| Official Windows startup and inventory research | Complete as documentation research | Official Roblox MCP page checked, cmd.exe /c %LOCALAPPDATA%\\Roblox\\mcp.bat, stdio, explicit studio_id, 33 documented tools |
| Live Windows Studio initialize/discovery/schema/content verification | **Passed: 47 tools, real registration, state/hierarchy text and JPEG** | [Live user run and independent local verification](windows-live-content-pass.md); reads/explicit screenshot only |
| Authenticated HTTPS tunnel round trip from Arena and controlled teardown | **Passed: remote 401/401/200 with exact nonce; post-stop HTTP 530** | [User-hosted tunnel and independent post-stop check](tunnel-roundtrip.md); empty local error file and user_stopped report |
| API/error/session/recovery contract | Complete as design | docs/api.md, requests.md, execution.md; no HTTP server claimed |
| Main/approval layout and initial keys | **Approved by user** | User selected Approve the baseline, including the / picker, on 2026-12-15; docs/ui-spec.md |
| Current Balanced tool map | Complete engineering baseline | docs/permissions.md; central exact-name preset plus YAML overrides |
| Dependencies and download/update trust | Complete design decisions | docs/dependencies.md; production downloader/updater not implemented |

**Phase 0 and Phase 1 are complete under their documented exit criteria.**
The earlier failed probes below are historical evidence, not current blockers.
The completed gates do not establish a production public relay, all-tool live
execution coverage, an independent security audit or a finished TUI. Phase 2 has
not started. Raw uploads and temporary connection credentials are not committed.

## Historical sandbox tunnel probe (failed, later superseded)

Official cloudflared Linux amd64 release: 2026.12.0. Downloaded from the official
GitHub asset and verified against its API-published digest:
`sha256:55a73f40dfac9bee4a3bde83d8e8ff9364ba35816c4921adca949dc4fb9ba3ef`.
Trust is same-publisher HTTPS/checksum integrity, not an independent signature.

`tools/probe_tunnel.py` starts a loopback-only synthetic origin with a fresh
in-memory bearer token, spawns a temporary quick tunnel, and tests missing/wrong/
valid authentication. No Studio, repository contents, personal data, or actual
credentials are served. It prints neither the token nor the temporary URL and
terminates the tunnel/server in its normal finally cleanup path.

Observed final diagnostic run:

```yaml
local_auth_statuses: [401, 401, 200]
temporary_url_created: true
https_roundtrip_passed: false
remote_missing_auth_status: null
remote_invalid_auth_status: null
remote_valid_auth_status: null
remote_failure: "URLError: [Errno -2] Name or service not known"
```

No HTTP status from the remote origin was received. Local auth success is not
proof of header forwarding through Cloudflare. Earlier startup/readiness attempts
also did not establish a successful remote round trip. The probe is a developer
feasibility tool, not the Phase 4 server/security implementation.

Reproduce with a separately verified local binary:

```sh
python tools/probe_tunnel.py --cloudflared /path/to/verified/cloudflared
```

## Windows Studio probe

With updated Roblox Studio running and its built-in MCP server enabled:

```powershell
cargo run --locked --example probe_studio > studio-probe.yaml
```

The example sends initialize/discovery only, **zero tools/call requests**. It reports
the negotiated supported version, discovered schemas and compatibility with the
current profile. On unsupported schemas it exits nonzero. Real runtime verification
must additionally cover representative content types in a deliberate test place;
this discovery probe alone cannot prove write/playtest/media behavior.

The output is gitignored and must be reviewed for environment-specific descriptions
before sharing/committing. A real Studio inventory can differ from website docs.

## Phase 1: local core with mock Studio

**Functional exit criteria met; implementation commit 11324d6 passed Windows and
Linux CI.** The core is not a public relay or security certification.
Verified workflow: https://github.com/goldggs/Studio-Tool-Relay/actions/runs/49769186105 .
Documentation-only evidence updates after that commit do not alter the code tested.

| Requirement | Implemented evidence |
| --- | --- |
| Validated YAML/domain/config types | Bounded parser, strict keys/version/limits, failed replacement preserves old config; tests/config.rs |
| Serialized ownership and bounded channels | One active call, writer capacity 1, reader capacity 16, idle notifications/fault monitoring |
| Representative mock MCP | Separate Rust process: discovery, references/validation fixtures, text/image data, errors, pagination, malformed/oversized frames, slow calls, disconnect, idle change/exit/flood |
| Pre-approval validation | Catalog/Relay tests, expected schema fragment and received type, no automatic correction |
| Exact approval / rejection notes | Immutable payload/target, policy recheck, note is not a permission change |
| Identity/results/expiry/cancel/recovery | Bounded retained records/results, no duplicate dispatch, typed terminal outcomes, uncertainty after accepted I/O, no restart exactly-once claim |
| Acceptance: invalid/denied requests do not dispatch | tests/execution.rs phase1_acceptance test, server-reported call count remains 1 for the only valid approved call |
| Acceptance: altered arguments cannot reuse approval | Same acceptance test plus target/payload conflict tests |
| Acceptance: duplicates do not execute twice | Original result/identity retained; duplicate start rejected; mock call count evidence |

Local verification on Rust 1.89.0:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
```

Result: formatting and Clippy pass; **70 Linux / 71 Windows integration tests pass**, plus three Python helper tests. Linux build used
an ephemeral target directory with debug symbols disabled to avoid slow workspace
linking. This does not change the source/lockfile or establish Windows runtime proof.

## Explicit later work, not hidden Phase 1 claims

Full TUI/persistence, production Studio launcher and Windows descendant ownership,
larger media/result retrieval, protocol-version negotiation/fallback, HTTP auth and
flood controls, signed updates and independent adversarial review remain later
phases. The supported schema profile is finite/offline, not arbitrary recursive
JSON Schema or a formal CPU/heap sandbox. Reconnection requires a new session, never
silently reuses approvals. Only the explicitly documented read/screenshot calls
were executed live; writes and all-tool live coverage are not claimed.


The guided final-gate package is now available. Its [build evidence](verification-package-build.md)
records exact artifact hashes, passing CI and the separate verified download test.
The [verification guide](../verification.md) specifies consent and independent
Arena-side checks. Gate closure is based on the returned live results and remote
checks linked above, not merely on shipping the harness.

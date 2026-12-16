# Dependency and artifact trust decisions

## Current foundation

| Dependency | Purpose | Configuration |
| --- | --- | --- |
| serde | Typed envelopes/config | Derive where needed |
| serde_json | MCP JSON | Committed lockfile |
| jsonschema | Runtime validation | Defaults disabled; no file/HTTP resolution |
| serde-saphyr | Bounded YAML parsing/serialization | Only deserialize/serialize features |
| ratatui 0.30.2 | Terminal layout/widgets/test backend | Defaults off; crossterm_0_29 backend only |
| crossterm 0.29 | Portable input, raw/alternate screen, paste | Defaults off; events/windows/bracketed-paste |
| tempfile 3.27 | Private same-directory staging and cross-platform atomic replace | No handwritten platform FFI |

Rust 1.89.0 is pinned; declared MSRV is 1.89 to match the maintained YAML parser.
This deliberately replaces the old 1.85.1 pin instead of claiming untested old
compiler support. Windows/Linux CI use the same pin and lockfile.

Config budgets: 64 KiB input, depth 16, 4096 nodes, 8192 parser events, no aliases or
anchors. No include/interpolation features. Reject duplicate/unknown keys, extra
documents, invalid types/versions and invalid numeric/cross-field limits. Errors do
not echo YAML. Replacement validates before mutation; the settings adapter now
adds atomic disk writes. Windows ACL hardening remains later work. Empty/default configuration can use `{}`.

Schema profile: internal acyclic JSON Pointer references, bounded graph traversal,
no network or filesystem lookup. Dynamic/recursive/external references are rejected,
not silently ignored. See catalog-and-mcp.md. Budgets are not a formal heap/CPU
sandbox; independent adversarial review and optional process isolation remain
Phase 6 hardening. No absolute-security claim is made.

## Planned runtime choices

- A maintained small HTTP server selected for resource-limit support, not raw crate
  count; no async stack without a demonstrated need.
- OS entropy through maintained getrandom-based code, and reviewed constant-time
  comparison rather than optimizer-sensitive handwritten comparisons.
- Selected download stack: ureq 3.x with one rustls provider (compression disabled),
  sha2 for SHA-256, and ed25519-dalek for signed bridge manifests. Current package
  metadata was checked: ureq 3.6.0 MSRV 1.85, sha2 0.11.3 MSRV 1.88, dalek 3.0.0
  MSRV 1.85, all compatible with the new 1.89 pin. Add/lock exact implementations
  only when Phase 5 needs them, reviewing features/advisories again. Bound redirects
  and lengths; normal certificate validation, no shell installers or TLS bypass.

## Cloudflared trust

Select a concrete official cloudflare/cloudflared GitHub release and exact platform
asset. Require its published SHA-256, bound size/redirects, hash before execution,
refuse missing/mismatched digests, stage downloads, and never execute partial bytes.
The disposable Linux feasibility binary was checked against the release API digest;
it is not bundled, committed, or production download code.

HTTPS and same-publisher checksums provide integrity relative to that trusted
publisher, not independence from a compromised release account. A checksum is not
a signature. Document the residual trust instead of promising perfect verification.
Windows download/install implementation remains Phase 5.

## Bridge updates

GitHub checks do not authorize installation; installation always requires explicit
local consent. Before enabling it, provision a maintainer signing key, embedded
public verification key and signed version/platform/hash manifest. Verify before
staged replacement and keep a rollback path. Missing/invalid verification disables
installation, not a prompt to bypass security. No key is invented or provisioned
here. Maintainer key provisioning is a Phase 5 prerequisite.

## Developer verification-only dependencies

The guided verification example/tests add dev-dependencies, not default application
runtime dependencies: getrandom 0.4 (OS CSPRNG, already transitive), base64 0.23
(strict inline-image decoding, already transitive, std only), sha2 0.11 (download
integrity/image hashes, defaults disabled), and Windows-only process-wrap 11.1
(MIT/Apache-2, MSRV 1.88; std/job-object/kill-on-drop only). The latter safely assigns
a suspended worker to a kill-on-close Windows Job Object before it resumes,
without adding unsafe code to this repository. No async runtime was selected.
The wrapper is confined to the harness, not a claim of a production Studio launcher.

The prototype downloader is a bounded bundled PowerShell helper, not a second
Rust HTTPS stack. It uses explicit consent, publisher/asset/SHA pinning and normal
TLS, but is not the product updater or an independently signed trust chain.
Process-only ExecutionPolicy Bypass is disclosed before download; no persistent
policy changes or admin elevation. CI exercises Windows PowerShell compatibility.

## Phase 2 terminal review

Ratatui (MIT, MSRV 1.88), crossterm (MIT) and tempfile (MIT/Apache-2, MSRV 1.63)
were checked against the pinned Rust 1.89 toolchain. Default Ratatui all-widgets,
calendar, macros and extra backend features are not selected. No async runtime,
file-watcher, shell editor launcher, logging framework or second terminal backend
was added. Standard channels supply bounded I/O; core request limits bound history.
The lockfile also records optional dependencies; that is not proof all are linked.

Official lifecycle guidance checked 2026-12-15:
- https://docs.rs/ratatui/0.30.2/ratatui/fn.try_init.html
- https://docs.rs/ratatui/0.30.2/ratatui/fn.restore.html
- https://www.ratatui.rs/recipes/apps/panic-hooks/

Use try_init with a pre-existing RAII restoration guard, restore on initialization
failure and Result exit, and preserve restoration before panic output. Panic output
is a static message, not an upstream-bearing payload. Cleanup is best effort;
forced termination/power loss cannot run a destructor or panic hook. PTY subprocess
tests verify normal/error/panic paths. The CLI Guidelines (https://clig.dev/) also
informed explicit help/recovery, TTY checks and restrained semantic color; that
guide does not itself specify fullscreen TUI layout. The approved UI spec remains
the layout authority.

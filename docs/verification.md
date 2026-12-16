# Guided Phase 0 verification

This is a disposable native Windows developer harness, not the relay app. No TUI,
public Studio endpoint, updater, production downloader, or production launcher is
claimed by shipping it. The separate Phase 2 mock TUI now exists; it is not part of this harness.
Raw user reports must not be committed.

## Build and run

```powershell
cargo build --locked --release --example verify_phase0
```

CI packages that executable with tools/windows-verification/{run-verification.cmd,
download-cloudflared.ps1,README.txt}, BUILD.txt and SHA256SUMS.txt. The separate
cloudflared executable is **not** bundled. A new unsigned developer binary can
trigger reputation warnings; do not advise disabling security software.

Extract the package, open an empty Baseplate in Edit mode, enable built-in Studio
MCP, and run run-verification.cmd. Menu 3 runs both tests; 1/2 isolate them. Each run
creates a new private verification-results-* folder. No Rust/Git/Python is needed
on the user's machine. Console output is factual labels and consent, not chat.

## Consent and Studio calls

The harness uses a fixed, locally compiled test plan, not agent-selected commands:

1. READ consents to list_roblox_studios, with bounded readiness checks for up to
   20 seconds at 500ms intervals (hard cap 64 requests). Only a successful,
   well-formed empty studios array triggers another query. Each in-flight call
   shares the overall readiness deadline; timeout disconnects the client. There
   are no write/targeted-call retries. The tool has no studio_id in its schema;
   the internal enumeration target label is never sent upstream.
2. If it remains empty, the report records no_registered_studio, wait duration and
   attempt count. No target prompt or targeted calls follow; menu 3 can continue
   the separate tunnel test. No auto-restart, auth bypass or unknown ID guessing.
3. Otherwise the user chooses a numbered discovered entry, then types TEST to
   confirm an empty Baseplate or saved test copy. The exact discovered ID is used
   for get_studio_state and search_game_tree. Free-form IDs are not accepted.
4. Hierarchy arguments are datamodel_type=Edit, path=Workspace, max_depth=1,
   head_limit=20. No automatic target correction, mode switch or place opening.
5. CAPTURE separately consents to screen_capture with capture_id set to
   StudioToolRelayVerification. No camera position/look-at parameters are supplied.
   Enter skips it. No video call is made.

Every call is validated against the current discovered catalog, including target
injection, before dispatch. This finite harness is not the app's approval UI or a
session grant. It does not read source, edit a place, execute Luau, save, publish,
start play, invoke plugins/Open Cloud or simulate input. It does enumerate instance
names/hierarchy and optionally captures a visual, so use a test place.

Normal responses remain limited to 64 KiB. The explicitly opted-in screenshot uses
Client::call_with_response_limit for an 8 MiB wire budget; the limit is restored on
success/error, cannot change a pending call, and is never an HTTP caller option.
Decoded images are limited to 4 MiB. PNG/JPEG MIME, strict base64 and magic bytes are
checked, not full pixel decoding. No image/resource URL is fetched. Missing inline
images, unknown block types, tool/protocol errors and budget violations are not
silently treated as success. Originating read calls must return text blocks.

The reader queue stays bounded at 16 events; an enlarged screenshot window can
therefore transiently queue up to 128 MiB raw frame bytes plus parsed JSON, clones
and allocator overhead from a malicious upstream. It is not a heap/CPU sandbox.
The harness is for a deliberate local trusted Studio process, not public input.

Private raw results and images are saved locally as private-* files. The shared
verification-report.json contains only tool names, content types, sizes/hashes,
status/error labels and stage counts, no result text/image/target values. Completed
stages are retained via studio-progress.json if a later test fails. Skipping the
screenshot cannot count as a passing live image test.

## Synthetic tunnel, independent of Studio

TUNNEL explicitly starts a synthetic-only test. DOWNLOAD separately authorizes the
bundled PowerShell helper when the versioned cloudflared binary is missing.

- Publisher: Cloudflare official GitHub release 2026.12.0.
- Asset: cloudflared-windows-amd64.exe, AMD64 only.
- SHA-256: d0e5ea55d46d0d28e5b55029f5a960b08751594634eb75e43652aeeb0082bcba.
- Source: official release API digest checked while preparing this harness.
- HTTPS certificate checks enabled. Redirects capped at five, HTTPS-only, no
  userinfo/nonstandard ports, only github.com/release-assets.githubusercontent.com/
  objects.githubusercontent.com hosts. Input streaming caps 100 MiB, 15-second
  read cancellation and a 180-second streaming deadline, with 120-second header
  timeout. Same-publisher checksum integrity, not an independent signature.
- Hash checked by PowerShell before installation and by Rust on every execution.
- PowerShell uses -NoProfile -NonInteractive with process-only ExecutionPolicy
  Bypass for this bundled script, not a system policy change or Defender bypass.
  Corporate policies may still block it. No admin elevation or config mutation.

A fresh 256-bit OS-random token protects a dedicated 127.0.0.1:ephemeral origin.
There is no Studio handler, file serving, proxy, shell dispatch or arbitrary API.
Authentication is checked before method/route handling, duplicate auth fails, and
GET /probe returns only a fixed synthetic marker plus an OS-random per-run nonce.
No CORS, no request logs, 8 KiB header cap, two-second total/250ms idle reads,
one connection at a time and one-second response write timeout. This is a finite
probe, not the Phase 4 flood-resistant HTTP implementation.

Local missing/wrong/correct auth must produce 401/401/200 before starting the
quick tunnel. cloudflared binds its metrics to loopback too, autoupdate is disabled,
uses HTTP/2 IPv4, and receives only this loopback origin. An explicit empty probe
config avoids reading the user's named-tunnel config. The harness drains bounded
log chunks without retaining request data. A printed hostname is not success.

The user explicitly uploads arena-connection.json here **while the console remains
open**. That file intentionally contains the disposable URL, token and expected
nonce for the synthetic-only check. It is not an Arena credential, and must not be
posted publicly, committed, or copied into the evidence report. The live origin
expires after 15 minutes, even without console input. Normal stop removes the
connection file and stops origin/cloudflared. Forced termination may leave a stale
connection file; no service remains once the owned tree is gone.

The outer executable uses process-wrap's JobObject + KillOnDrop, assigning its
worker before it resumes. Spawned MCP/download/cloudflared descendants belong to
that Windows kill-on-close Job Object. The already-running Studio is not a child.
An independent 20-minute watchdog kills the worker tree, including stalled input.
Do not invoke internal --worker directly. The Windows CI job test verifies tree
termination; console-close behavior on an actual user PC is still a manual gate.
This harness ownership does not implement production Client descendant management.

## Arena-side evidence collection

Only after the user shares the synthetic connection file:

```sh
python tools/check_tunnel.py /home/user/uploads/arena-connection.json --output /home/user/tunnel-roundtrip.json
```

It validates the fixed synthetic kind, route, quick-tunnel hostname, token/nonce
encodings and lifetime; never follows redirects or prints/writes the token/URL.
Missing and wrong credentials must return 401; correct credentials must return
200 and exactly this run's synthetic marker/nonce. Bounded retries allow startup
propagation. DNS/network failure is a failed feasibility check, not auth failure
or a pass. Preserve the actual diagnostic statuses in the evidence ledger.

After these checks, ask the user to press Enter in the test window. Keep the
already-uploaded connection file private for a final check:

```sh
python tools/check_tunnel.py /home/user/uploads/arena-connection.json --stopped --output /home/user/tunnel-after-stop.json
```

The stopped check requires a remote HTTP failure status other than the live
origin's 200/401/404; DNS failure alone is not proof of deliberate teardown.
Even a remote error only proves the old endpoint is no longer serving that test,
not independently that every Windows process was reaped. Ask the user to report
observed cleanup and any errors. Then request verification-report.json and
verification-errors.txt, after review, not the private raw files/images.

## Automated coverage and remaining gates

Rust tests cover exact/missing/wrong/duplicate auth, no alternative routes/methods,
header/malformed input limits, loopback binding, actual HTTP self-checks, origin
shutdown/expiry, URL extraction, content shapes, image signatures and scoped larger
MCP result budgets. Windows additionally tests kill-on-close job tree termination.
Python tests cover connection/lifetime validation and redirect refusal. CI validates
and runs the downloader under Windows PowerShell, verifying the pinned download.

Live text/image and external HTTPS evidence has now returned successfully, with
a controlled stop and independent post-stop check. See
[evidence/tunnel-roundtrip.md](evidence/tunnel-roundtrip.md) and the Phase 0/1 ledger.
Shipping the harness alone was not counted as this live evidence. Record skipped/failed tests as such;
do not silently promote a developer executable to the product or skip Phase 2.


### Registration readiness research

A successful initialize/tools-list handshake does not prove an editor has joined.
The user's first content probe returned a successful text result with studios=[],
including after switching to a saved place. The old harness immediately listed once
and incorrectly requested an ID anyway. Both are harness defects now covered by
registration/selection tests. A startup race is plausible, not established on this
PC merely by observing an empty list.

A community integration reported a measured few-second Windows registration delay
and addressed it with bounded polling:
https://github.com/ramenvr/autopilot/pull/44 . Roblox's forum separately contains
reports of stale/missing instance registration and Studio/helper auth failures:
https://devforum.roblox.com/t/4729586 and https://devforum.roblox.com/t/4960526 .
These are reports, not proof of the user's cause. No proposed authentication-
disabling flag workaround is applied. If a bounded wait still finds nothing, ask
for Studio version and its MCP panel indicator/error; do not request auth.token
contents, delete settings/version folders, stop unrelated clients, or weaken auth.

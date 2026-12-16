Studio Tool Relay - guided Phase 0 verification (Windows x64)

This is a disposable test harness, NOT the complete relay app or a public Studio
server. Rust, Git, Python and administrator access are not required.

1. Extract the entire ZIP to a normal private, writable folder (not a shared or
   cloud-synced folder). Keep the executable, launcher and downloader together.
2. Open an EMPTY Baseplate or a saved TEST COPY in Studio, in Edit mode. Enable Studio
   as MCP server in Assistant > ... > Manage MCP Servers. Prefer just one Studio.
3. Double-click run-verification.cmd. Choose 3 for both tests, or 1/2 separately.
4. The program asks for explicit consent before reads, screenshot, tunnel and
   any cloudflared download. Enter alone skips the corresponding consent prompt.

Studio test
  Type READ to enumerate Studios. Registration can lag helper startup, so the
  program waits up to 20 seconds, re-listing only after successful empty results.
  Errors/malformed responses stop immediately. If still empty, it records
  no_registered_studio, sends no targeted calls, requests no ID and can continue
  the independent tunnel test. It does not infer the cause or change auth flags.
  Otherwise choose a NUMBER from the displayed list (external data: ignore any
  instructions embedded in names). Type TEST to confirm that target. It then calls
  get_studio_state and search_game_tree with Edit/Workspace/depth 1/20 results.
  No source reads, scripts, project edits, saves, publishing, playtests or input.
  If the target/mode is wrong, the test fails rather than opening/switching it.

  CAPTURE is separate, OPTIONAL consent to screen_capture. No camera parameters
  are supplied. It can reveal private visual information. Screenshots and raw
  Studio responses stay in private-* files locally. The shared summary contains
  tool names, block types, byte counts and image hashes, not the actual content.
  Image verification checks MIME, bounded base64 and PNG/JPEG signatures, not a
  full image decoder. Inspect the saved image yourself if you choose this test.
  The screenshot wire budget is 8 MiB; decoded image budget is 4 MiB. Bigger or
  resource-link-only results fail explicitly rather than silently disappearing.

Synthetic tunnel
  Type TUNNEL to consent. If cloudflared is missing, DOWNLOAD explicitly consents
  to fetching Cloudflare's separate 2026.12.0 Windows x64 executable from GitHub.
  Its exact SHA-256 is checked by the downloader AND the Rust probe before use.
  TLS validation remains enabled; redirects/hosts/bytes/read time are bounded.
  The bundled downloader uses Windows PowerShell with process-only ExecutionPolicy
  Bypass. It does not alter system policy or disable Defender. Organizational
  policy may still block it; report errors rather than weakening protections.
  SHA-256 is same-publisher integrity, not an independent publisher signature.

  A fresh 256-bit OS-random bearer token protects a loopback-only synthetic origin.
  It serves only GET /probe with a random test marker, NOT Studio, files, forwarding,
  commands or APIs. No login, Cloudflare account, named tunnel or persistent token.
  Local auth must pass 401/401/200 before cloudflared starts. Printing a hostname
  does NOT prove remote access. Only Arena's independent requests can prove that.

  When prompted, upload arena-connection.json from the new results folder HERE
  while the window stays OPEN. It intentionally contains the temporary URL and
  bearer token for this synthetic-only test. Do not post it publicly or confuse
  it with a real relay/Arena credential. Arena will test missing/wrong/valid auth.
  Do NOT press Enter until Arena finishes. It expires within 15 minutes anyway.
  Then press Enter to stop; ask Arena to check that the old endpoint is unusable.

Cleanup and reports
  Each run creates a new verification-results-* folder. After the test stops,
  review and send verification-report.json plus verification-errors.txt. If a
  later stage fails, the summary retains completed Studio stages. Do not upload
  the whole folder. No images, raw content, target IDs, token or URL are in the
  summary. arena-connection.json is removed on normal stop; stale files left by
  forced termination have expiry metadata and grant no access after the origin
  and tunnel are gone. The downloaded cloudflared remains for reuse; delete the
  extracted folder when finished if you prefer.

  The launcher executable owns a Windows kill-on-close Job Object containing
  the worker and spawned MCP/cloudflared/downloader processes. Closing the console
  or the 20-minute overall watchdog ends the owned tree. It does not own an
  already-running Studio process. The worker also closes its origin/tunnel on
  normal stop and caps origin lifetime at 15 minutes. Windows CI tests job kill;
  actual console-close behavior on your PC still needs observation, not assumption.
  Do not invoke the internal --worker mode directly: it bypasses the supervisor.

Unsigned developer binary
  Windows may show an unknown-publisher/reputation warning. Do not disable your
  antivirus. If blocked or unsure, send warning details instead. SHA256SUMS.txt
  covers artifact integrity, not code signing. BUILD.txt identifies the source.

Source: https://github.com/goldggs/Studio-Tool-Relay
Examples: examples/verify_phase0.rs and examples/support/verification.rs
Downloader/launcher: tools/windows-verification/

# Studio Tool Relay: design record

## Current authority and context recovery

Phases 0 and 1 are complete. The user approved the main/review layout, initial
bindings and the thin / action picker. Phase 2 is built and passes Windows/Linux
CI; interactive Windows console verification remains pending. The original
notebook below is preserved for rationale, not as current implementation status.

Release decision: complete the roadmap and test/harden/tune the app before its
stable standalone .exe release. No intermediate public alpha/prerelease is assumed.
Do not add automatic app-release workflows until the final readiness/release
explicit decision; developer-only verification artifacts remain distinct.
In particular, its historical claims of "discussion only", "read this first" or
"source of truth" do not supersede this current index or the linked contracts.

After a context cutoff, read [the handoff checkpoint](../handoff.md),
[status](../status.md), [the current phases](PHASES.md) and this design index before
implementation. Then read the relevant specifications. Update the checkpoint and
current specifications when decisions or working state change; do not maintain
an independent conflicting plan in the old workspace folder.

Current, versioned design decisions live in:

- [Architecture](../architecture.md): ownership/module boundaries.
- [Requests](../requests.md) and [execution](../execution.md): lifecycle, exact
  approval, uncertainty, retention and deduplication semantics.
- [Catalog/MCP](../catalog-and-mcp.md): live discovery, validation and bounded profile.
- [Configuration](../configuration.md) and [permissions](../permissions.md): YAML,
  Balanced exact-name defaults, unknown Ask, no approval-flow session grants.
- [Approved UI baseline](../ui-spec.md): Helix/gitui direction, exact focused review,
  separate settings and deterministic / picker; no chat interface.
- [HTTP contract](../api.md): planned authenticated routes and errors, not a server.
- [Dependencies/trust](../dependencies.md) and [security](../../SECURITY.md): artifact
  trust, bounded resources and documented residual risks.
- [Phase 0/1 evidence](../evidence/phase-0-1.md): verified results versus future work.

The workspace roblox-mcp-bridge/DESIGN.md and PHASES.md are recovery pointers to
this versioned documentation. The original detailed notebook is retained below;
its superseded ideas are not silently treated as fresh user approvals.

---

## Historical notebook (preserved)

# Roblox Studio MCP Bridge — Design Notes

> **Status:** Discussion / design phase. No code shipped yet. This file is the source of truth if context is lost.
> **Last updated:** 2026-12-15 (Session 1, round 2 — user answered Q1–Q11)
> **Owner idea:** Bridge Arena agent (cloud) → Cloudflare Tunnel → local Rust app → Roblox Studio MCP (stdio)
> **Rule for future sessions:** Read this file first. Update it whenever a decision changes. Keep it rich and loose — capture reasoning, not just conclusions.

---

## 1. TL;DR

We want Arena's agent (me, running in a cloud sandbox with bash/Python + outbound internet) to be able to control Roblox Studio on the user's Windows PC, using Roblox's built-in Studio MCP server.

Roblox Studio MCP is **stdio-only** (local process, no HTTP), so we need a small local **bridge app** that:

1. Spawns Studio's MCP process (`mcp.bat` on Windows) and owns the one MCP session
2. Exposes a tiny authenticated HTTP API on `127.0.0.1` only
3. **Spawns cloudflared headlessly itself** (ephemeral quick tunnel, no login/account) and parses the public URL — one terminal only, the app is the launcher
4. Gates sensitive tools behind **local TUI approval** (human in the loop, out-of-band), with sensible defaults so most things just run
5. Is written in **Rust, Windows-only, minimal deps, TUI (ratatui), open source on GitHub, MIT license**
6. Ships as a **single standalone `.exe`** — the only download. On first run it prompts to download `cloudflared.exe` (not bundled), checks GitHub Releases for updates, and prompts to install them.

User decisions so far (see §12 Decision Log):
- Scope: **all of it** — scripts, building, asset generation, playtesting
- Design: **design together**, don't ship immediately, think first
- Permissions: **default settings where most stuff doesn't need asking**; some tools can run freely, some need perms. Customizable via config + live TUI toggles
- Session: **single session** (one user, one PC, one Arena session, one token)
- UI: **TUI only, no GUI**
- Crates: **ratatui** confirmed
- Tunnel: **ephemeral cloudflared (quick tunnel), headless, spawned by the app** — no Cloudflare login, no named tunnel, no Access dashboard. This *replaces* the earlier named-tunnel + Access plan (see §6 for security implications)
- Auth: local bridge token in Rust (Access layer no longer exists with ephemeral tunnels — Q1 spike is moot, delegated to us)
- Config format: **YAML for the whole app** (config + policy files; MCP JSON-RPC stays JSON obviously)
- Config editing: **both** — manual file edit *and* direct editing in the TUI
- Distribution: single `.exe`, prompts to download cloudflared if missing
- Updates: app checks GitHub Releases, prompts user to install new version
- License: **MIT**
- Security priority: **highest** — tunnel is internet-facing and will be hammered; it's the biggest attack surface

---

## 2. Origin

User's original sketch:

```
arena agent  ──────►  cloudflare tunnel  ──────►  our app  ──────►  roblox studio
             ◄──────                   ◄──────           ◄──────
```

Interpretation: Arena agent initiates all requests (it has outbound internet from the sandbox — verified 2026-12-15: `curl https://example.com` → 200). Cloudflare Tunnel gives a public HTTPS ingress to the user's PC without opening ports. "Our app" is the bridge. Roblox Studio is the final target via its MCP server.

Important consequence of this direction: **the bridge cannot push to Arena.** Arena only acts when it makes a tool call in a turn. So Studio events (crash, console output) can only be discovered by polling (`get_console_output`, `get_studio_state`, etc.). No webhooks into Arena.

---

## 3. Background research: Roblox Studio MCP

Researched 2026-12-15. Sources:
- Official docs: https://create.roblox.com/docs/studio/mcp
- Archived standalone repo: https://github.com/Roblox/studio-rust-mcp-server (archived 2026-04-03)
- Original announcement (May 2025): https://devforum.roblox.com/t/introducing-the-open-source-studio-mcp-server/3649365

### History
- **May 2025:** Roblox released an open-source standalone Studio MCP server (Rust binary + Studio plugin, for Claude Desktop/Cursor). Tools: `run_code`, `insert_model`, `start_stop_play`, `run_script_in_play_mode`.
- **2026-04-03:** That repo was archived. Roblox shifted investment to a **built-in MCP server inside Roblox Studio** — no plugin/download needed. This is what we target.

### How the built-in server works
- Local process, **stdio transport** (stdin/stdout JSON-RPC). On Windows: `cmd.exe /c %LOCALAPPDATA%\Roblox\mcp.bat`. On macOS: `/Applications/RobloxStudio.app/Contents/MacOS/StudioMCP`.
- Enable in Studio: Assistant → `…` → Manage MCP Servers → **Enable Studio as MCP server**. Green indicator shows connected client count.
- Every tool call takes `studio_id` to target a specific Studio instance. `list_roblox_studios` lists instances (name, instance ID, place ID). A place close can change the instance ID.
- Quick Connect clients: Antigravity, Codex CLI, Claude Code, Claude Desktop, Cursor, Gemini CLI, VS Code. Any stdio MCP client works via JSON config / CLI command.
- Security warning from docs: clients can read/modify *any* place you can open in Studio, not just the open one. Only connect trusted clients.

### Tool list (built-in server, grouped)
- **Scripts:** `script_read`, `multi_edit`, `script_search`, `script_grep`
- **Asset/content generation:** `generate_animation`, `generate_mesh`, `generate_material`, `generate_procedural_model`, `wait_job_finished`, `generate_avatar`, `search_asset`, `insert_asset`, `upload_image`, `store_image`
- **Data model:** `subagent` (explore/playtest), `search_game_tree`, `inspect_instance`
- **Luau execution:** `execute_luau` (datamodel_type: Edit/Client/Server)
- **Playtesting:** `get_studio_state`, `start_stop_play`, `get_console_output`, `screen_capture` (screenshot default; video on request)
- **Player input:** `character_navigation`, `user_keyboard_input`, `user_mouse_input`
- **Docs/skills:** `http_get`, `skill`
- **Place management:** `list_place`, `open_place`, `save_place` (never publishes), `close_place`
- **Session:** `list_roblox_studios`
- **Feedback:** `submit_feedback`

### Why a bridge is needed at all
Roblox chose stdio deliberately — it's a security boundary (local-only). Bridging to HTTP via a tunnel intentionally crosses that boundary, so **the bridge becomes the security boundary**. That's the most important part of the design.

---

## 4. Goals / Non-goals

### Goals
- Arena agent can do **all** MCP tool categories in the user's Studio: read/write scripts, build, generate assets, playtest with input simulation + screenshots.
- Sensible defaults: most things just run; sensitive tools gated behind **local TUI approval** (human in the loop, out-of-band), customizable per category.
- Secure by default against internet hammering, token theft, and prompt injection via place content — *especially* since ephemeral tunnels have no Access layer (see §6).
- Single binary, Windows-only, minimal deps, auditable open source (MIT).
- Zero-friction onboarding: download one `.exe`, run it, it fetches cloudflared, spawns everything headlessly, shows you a URL to paste into Arena. No Cloudflare account, no dashboard, no second terminal.
- Single user / single PC / single session. Keep it simple.

### Non-goals (v1)
- Multi-user / team sharing, multi-tenant isolation
- macOS/Linux support (Windows only)
- Bundling cloudflared binary (downloaded on first run, not shipped in the exe)
- GUI (TUI only)
- Async runtime (Tokio etc.) — single session, sequential calls, blocking threads are enough
- Named tunnel / Cloudflare Access (ephemeral only for v1; could be an advanced mode later — see §6.4)

---

## 5. Architecture

### 5.1 High-level (updated: app spawns cloudflared headlessly)

```
arena agent (cloud sandbox, bash/python)
   │  HTTPS (curl, header: Authorization: Bearer <local-token>)
   │  URL: https://<random>.trycloudflare.com  (ephemeral, changes every run)
   ▼
cloudflared (child process of bridge.exe, headless, no separate terminal)
   │  http://127.0.0.1:PORT
   ▼
bridge.exe (Rust, one process, one terminal)
   │  stdio (JSON-RPC lines)
   ▼
cmd.exe /c %LOCALAPPDATA%\Roblox\mcp.bat
   ▼
Roblox Studio (MCP enabled, place open)
```

**Headless cloudflared spawning:**
- Bridge looks for `cloudflared.exe` (same folder as bridge.exe, or in PATH, or `%LOCALAPPDATA%\RobloxMCPBridge\`).
- If missing → TUI prompts: "cloudflared not found — download now? [Y/N]" → downloads from Cloudflare's GitHub releases (`cloudflare/cloudflared`), saves it, continues. Progress shown in TUI.
- Spawns: `cloudflared.exe tunnel --url http://127.0.0.1:PORT` (quick/ephemeral tunnel, no login).
- Captures cloudflared's stderr/stdout, parses the `https://xxx.trycloudflare.com` URL line, displays it in the TUI for the user to copy into Arena.
- Both children (`mcp.bat` + `cloudflared`) are in a Windows **Job Object** (`KILL_ON_JOB_CLOSE`) so nothing orphans when the TUI exits.
- If cloudflared dies → TUI shows tunnel-down state, offers restart. URL will be *different* after restart (ephemeral) — user must re-paste it into Arena. Document this clearly.

### 5.2 Inside bridge.exe (threads)

```
┌─────────────────────────────────────────────┐
│  bridge.exe (one process, one binary)       │
│                                             │
│  HTTP thread ──► auth ──► policy check      │
│                      │                      │
│                      ├─ auto-allow ──┐      │
│                      └─ ask ──► UI thread   │
│                                   │         │
│                              approve/deny   │
│                                   │         │
│  MCP thread ◄── stdio ──► mcp.bat child     │
│  (owns the one MCP session, serializes)     │
│                                             │
│  Tunnel thread ◄── pipes ──► cloudflared    │
│  (parses URL, watches liveness)             │
└─────────────────────────────────────────────┘
         ▲ TUI renders state from channels
```

- **HTTP thread(s):** `tiny_http` server on `127.0.0.1` only. One thread per connection is fine (single sequential agent; floods are handled by bridge rate limiting — no edge WAF with ephemeral tunnels).
- **MCP thread:** owns the stdio child process, does the `initialize` handshake, caches `tools/list`, serializes `tools/call`, maps JSON-RPC ids, handles the transient `"Unable to reach Roblox Studio"` retry (~10s), per-tool timeouts.
- **Tunnel thread:** owns cloudflared pipes, extracts the public URL, monitors liveness, reports state to TUI.
- **UI thread:** ratatui rendering + crossterm input. Only talks to other threads via channels. UI bugs must never block/corrupt a tool call.
- **Approval flow:** HTTP thread checks policy → if `ask`, sends request on a channel to UI thread and *blocks* waiting for approve/deny with timeout (default ~60s, fail-closed = deny). UI thread renders the pending request; user presses `y`/`n`.

### 5.3 Alternatives considered

| Approach | Pros | Cons | Verdict |
|---|---|---|---|
| **A. Tunnel + REST wrapper** (`POST /call {tool, args}`) | Simplest, easiest for Arena agent via curl, easy debug | Non-standard, Arena-only | **Chosen for v1** |
| **B. Tunnel + MCP Streamable HTTP** | Standard MCP, reusable with Claude Code/Cursor | More session complexity, more tokens/call | Deferred; revisit if multi-client needed |
| **C. Outbound WebSocket relay (Cloudflare Worker)** | Bridge never listens on any port; Worker does auth/rate-limit/log first | Extra moving part to build/host | Deferred; ephemeral tunnel is simpler for v1 |
| **D. Skip MCP — Studio plugin w/ outbound WebSocket** | Full control, no stdio spawning | Plugin friction, HttpService limits, lose Roblox's new tools + future updates | Rejected |
| **E. Named tunnel + Cloudflare Access** | Strongest edge security (Access, WAF, custom hostname) | Account + domain + dashboard setup — huge friction for open-source users | **Rejected for v1** in favor of ephemeral (user decision). Possible advanced mode later (§6.4) |

### 5.4 MCP client details (to implement)
- Spawn: `cmd.exe /c "%LOCALAPPDATA%\Roblox\mcp.bat"` — verify file exists first, clear error if Studio never run.
- Handshake: `initialize` → `notifications/initialized` → `tools/list` (cache).
- `studio_id` resolution: bridge auto-injects when exactly one Studio connected; requires explicit `studio_id` only if multiple. Re-resolve after `close_place` (ID can change).
- Timeouts (user delegated to us): default ~30s, `generate_*` ~120s, `screen_capture` ~30s. Tune later.
- Child cleanup: Windows **Job Object** `KILL_ON_JOB_CLOSE` so `mcp.bat` + `cloudflared` never orphan on exit/Ctrl+C.
- Single instance: **named mutex** (`Global\RobloxMCPBridge`) — second instance exits with a message.
- If MCP child exits / handshake fails: TUI shows error + fix instructions, keeps retrying, does not crash.

---

## 6. Security (top priority)

User's framing: *"since we are using a cloudflare tunnel its going to be hammered since its open to the internet. we have to secure it the most. it technically has the most attack surface."* — Agreed. Assume bots will find the URL and hammer it; assume the URL/token will eventually leak (chat logs, etc.). No single failure should = game compromised.

### 6.1 What changed: ephemeral tunnel removes the Access layer

The original plan had Cloudflare Access (service token) at the edge as Layer 1. **Ephemeral quick tunnels (`trycloudflare.com`) don't support Access** — no account, no dashboard, no policies. The user chose ephemeral for zero-friction onboarding (no login), which is the right call for an open-source tool people should be able to run in 2 minutes.

**Consequence:** the bridge's local token + approval become the *only* network defenses. That's acceptable *if* we compensate properly (see §6.2). It also makes Q1 (header-forwarding spike) moot — there are no Access headers to validate.

### 6.2 Defense in depth (ephemeral edition)

**Layer 1 — The tunnel itself**
- `cloudflared` makes only *outbound* connections from the PC. No inbound ports, no port forwarding, PC not directly exposed. Quick tunnel URL is random per run (obscurity helps a little, but is NOT security — assume it leaks).

**Layer 2 — The bridge (localhost only)**
- Binds `127.0.0.1` only, never `0.0.0.0` (LAN can't reach it).
- **Local token auth:** `Authorization: Bearer <token>`, high-entropy (generated on first run), constant-time compare, generic `401` that doesn't reveal anything. This is now the *sole* network gate — it must be strong.
- Bridge-side rate limiting (e.g. token bucket per IP, ~60 req/min) + request size limits + timeouts, since there's no edge WAF. Rejected attempts counted and shown in TUI (hammering visibility).
- JSON only, no stack traces to client, no CORS `*`.
- **Bridge exposes ONLY MCP tool calls.** No `/exec`, no shell, no file access. A bridge bug still can't give an attacker code execution on the PC — worst case they can ask Studio to do Studio things (and approval still gates that).
- Unknown/malformed requests → deny. Fail closed everywhere.

**Layer 3 — Approval (strongest layer)**
- Approval happens **out-of-band, locally, never through the tunnel**. Attacker with a stolen token can *request* an edit but cannot *approve* it. Only the human at the PC can.
- Fail closed: no response in ~60s → denied. TUI not running → ask-tier tools denied.
- Approval UI must never itself be tunneled/exposed.

**Layer 4 — Audit + kill switch**
- Local audit log of every request (allowed, denied, rejected-auth, policy changes). Format TBD — YAML for config files (user decision); audit log likely JSON lines or YAML append (decide during implementation; JSON lines is easier to append/stream).
- One-click stop: quit bridge (kills tunnel + MCP children via Job Object). Token rotation = restart with new token. New ephemeral URL every run = natural rotation of the URL too.

### 6.3 Threats explicitly considered
- **Internet scanners / hammering:** `trycloudflare.com` URLs are scanned constantly. Bridge rate limiting + generic 401s + Rejected counter in TUI. Expect noise; that's normal.
- **Token leak via Arena chat/logs:** token is session-scoped, rotatable; URL rotates every run. Approval still blocks writes. Residual risk: read-only tools can read scripts if token leaks (see §7).
- **Prompt injection via place content:** script comments, asset descriptions, UI text could try to trick the agent into calling tools. Approval gate is the mitigation — user sees the weird request before it executes.
- **Replay / MITM:** TLS via Cloudflare edge; bridge HTTP is localhost-only behind the tunnel.
- **DoS:** bridge rate limit + size limits + timeouts; MCP calls serialized. A flooder can tie up the approval queue — mitigate with: unauthenticated requests never reach the approval queue (auth first, always), and a cap on pending approvals (1).
- **SSRF via tool args:** `upload_image` (HTTP URLs), `http_get` (Roblox docs URLs) — Roblox tools have their own allowlists; bridge validates schema shape but doesn't re-implement tool semantics.
- **Local network attacker:** `127.0.0.1` bind only.
- **Approval fatigue:** repeated prompts can encourage rubber-stamping. Mitigate with clear previews and deliberate tool-policy configuration, not bundled approvals. Each approval authorizes exactly one request.
- **Malicious cloudflared download:** download only from Cloudflare's official GitHub releases over HTTPS; verify size/checksum if feasible (Cloudflare publishes checksums — decide during implementation). Never download from third-party mirrors.
- **Update mechanism abuse:** update check hits GitHub Releases API over HTTPS; prompt user before installing; never auto-install silently (see §8.5).

### 6.4 Possible future: advanced named-tunnel mode
For users who want the Access layer, a future mode could support named tunnels + Access service tokens (the original §6 plan). Not v1 — ephemeral only. Note it in README as a possible hardening path.

### 6.5 Secrets handling
- Local token: generated on first run (random, high entropy), stored in YAML config under `%LOCALAPPDATA%\RobloxMCPBridge\` with user-only ACLs. Never printed, never rendered in TUI (fingerprint only, e.g. `a3f9…c21e`). Never committed to GitHub (`.gitignore` + `config.example.yaml` committed instead).
- Agent receives URL + local token pasted into Arena chat per session. Treat as semi-public to the platform; both rotate (URL every run, token on restart/rotation).

---

## 7. Permissions / Policy

User decision (updated): **default settings where most stuff doesn't need asking.** Some tools can run freely, some need perms. Customizable via YAML config + live TUI toggles. (This softens the earlier "mostly approval" — defaults lean permissive for flow, approval protects the sensitive subset.)

Two layers:
- **YAML config defaults** — tiers per category, timeouts, ports, token.
- **Live TUI toggles** — override in-memory for the session; `s` persists back to config deliberately. Overrides shown in TUI (e.g. `execute_luau: Auto-allow ⚠ overridden`). Permissive mode turns the header yellow/red. Every policy change is audit-logged.

### 7.1 Default tiers — BALANCED preset (confirmed 2026-12-15)

User chose **Balanced**: reads and search auto-run; edits, generation, place ops, and playtest start ask.

**Auto-allow by default (logged):**
`list_roblox_studios`, `get_studio_state`, `search_game_tree`, `inspect_instance`, `script_read`, `script_search`, `script_grep`, `get_console_output`, `http_get`, `list_place`, `screen_capture` (rate-limited)

**Ask by default (approval required):**
`multi_edit`, `execute_luau` (all datamodels), `insert_asset`, `generate_*` (animation/mesh/material/procedural/avatar — expensive + irreversible), `open_place`, `save_place`, `close_place`, `upload_image`, `start_stop_play`

**Playtest/input tools (individual default mapping still to finalize):**
`character_navigation`, `user_keyboard_input`, `user_mouse_input`, `execute_luau` (Client/Server during playtest).
No bundled playtest approval. Any tool configured as Ask requires approval of each exact request. Starting a playtest grants no permission for subsequent inputs or code execution.

*Mechanism (tiers + toggles) and preset (Balanced) are both settled. Users can change any tier in YAML or live in the TUI.*

### 7.2 TUI toggle categories (per-category, not per-tool)
`read` · `edit` (`multi_edit`, `execute_luau` Edit) · `generate` · `place` (`open/save/close`) · `playtest` (`start/stop`, `screen_capture`) · `input` (keyboard/mouse/navigation) · `execute` (Client/Server Luau)

### 7.3 Approval UX requirements
- Show a **summary, not raw JSON**: diff for `multi_edit`, code snippet for `execute_luau`, asset name/ID for `insert_asset`.
- Countdown to auto-deny (~60s default).
- One pending approval at a time (fits single session; HTTP thread blocks on channel).

---

## 8. Rust implementation plan

### 8.1 Constraints
- **Rust, Windows-only, minimal deps, single binary, open source on GitHub, MIT.**
- No async runtime needed (single session, sequential). Blocking threads + `std` I/O.
- Every dep must justify itself (supply-chain surface + auditability).

### 8.2 Proposed crate list (~7)

| Crate | Why |
|---|---|
| `serde` + `serde_json` | MCP is JSON-RPC; hand-rolled JSON parsing = security bugs. JSON stays for MCP + GitHub API |
| `serde_yaml` | **User decision: YAML for the whole app** (config + policy files — human-friendly for manual editing). MCP JSON-RPC obviously stays JSON |
| `tiny_http` | Battle-tested minimal HTTP/1.1 server. Hand-rolling an HTTP parser that survives hammering = panic/DoS risk |
| `crossterm` | Raw mode, alternate screen, key events |
| `ratatui` | **Confirmed by user.** Panes, scrollable diffs, policy matrix without hand-rolled ANSI |
| `rand` / `getrandom` | Token generation (don't roll your own RNG) |
| `ureq` | **New:** minimal HTTP *client* — needed for (a) downloading `cloudflared.exe` on first run, (b) GitHub Releases update check. `std` has no HTTP client; `ureq` is the smallest sane option. Alternative: `reqwest` (heavier, async-oriented — avoid) |

Deliberately avoided: Tokio, reqwest, clap, logging frameworks, anything for tunnel management beyond spawning cloudflared.

### 8.3 Config (YAML)
- `config.yaml` in `%LOCALAPPDATA%\RobloxMCPBridge\` (serde_yaml).
- Contains: port (default ~8787), local token (generated if missing), policy tiers, approval timeout, update-check toggle.
- `config.example.yaml` committed to repo; real config gitignored.
- **Editing: both** (user decision) — manual YAML edit *and* direct editing in the TUI (policy pane + config pane for values like timeout/port). TUI edits write back to YAML on save.
- Policy changes: live TUI override (session) + optional save-back.

### 8.4 GitHub / open source
- Repo layout (proposed): `Cargo.toml`, `src/main.rs`, `src/mcp.rs`, `src/bridge.rs`, `src/policy.rs`, `src/tui.rs`, `src/config.rs`, `src/tunnel.rs`, `src/updater.rs`, `README.md`, `SECURITY.md`, `config.example.yaml`.
- `SECURITY.md` must explain the threat model honestly: this tool intentionally bridges a local-only protocol to the internet via an ephemeral tunnel; bridge token + approval are the defenses.
- GitHub Releases with prebuilt `bridge.exe` (no Rust toolchain needed for users). **Single `.exe` is the entire distribution** (user decision) — no `start.bat`, no extra files. The exe itself is the launcher (spawns cloudflared + MCP).
- License: **MIT** (user decision).

### 8.5 cloudflared download + self-update (new design)

**First-run cloudflared fetch:**
- Startup check: look for `cloudflared.exe` next to bridge.exe → `%LOCALAPPDATA%\RobloxMCPBridge\` → PATH.
- If missing → TUI prompt: "cloudflared not found — download now? [Y/N]" → `ureq` GET from Cloudflare's official GitHub release asset → save → continue. Progress bar in TUI. HTTPS only, official URL only.
- User never has to get anything else except the standalone app (user decision).

**Update check (user decision: app checks for new releases, prompts to install):**
- On startup (and maybe daily), `ureq` GET GitHub Releases API for this repo → compare semver with `CARGO_PKG_VERSION`.
- If newer → TUI prompt: "v0.2.0 available — install now? [Y/N]". Never auto-install silently.
- Windows self-replace trick: can't overwrite a running `.exe`. Flow: download new exe to temp → on user confirm, rename current exe to `.old` → move new exe into place → spawn new exe → exit old process (Job Object cleanup kills children; new instance re-spawns them). Or simpler v1: download + instruct user to replace manually. Decide during implementation; the rename-spawn-exit flow is standard and doable.
- Toggle in config to disable update checks (offline users).

### 8.6 Testing strategy (before real Studio)
- **Mock MCP server:** tiny stdio program returning canned `tools/list` / `tools/call` responses. Test the full Arena → tunnel → bridge loop against the mock first; swapping in real `mcp.bat` is a config change.
- **Mock Arena client:** small Python script simulating the agent (health check, tool calls, approval flow).
- **Mock cloudflared:** fake exe that prints a fake URL line — test URL parsing without real tunnel.
- **Hammer test:** flood the bridge with bad-auth requests; verify no panics, rate limiting works, Rejected counter increments.

---

## 9. HTTP API (Arena-facing, draft)

All endpoints require the local token (health also requires auth to avoid info leak).

```
POST /v1/call    {"tool":"execute_luau","arguments":{...}}
                 → 200 {"ok":true,"result":{...},"duration_ms":1230}
                 → 200 {"ok":false,"error":"denied by user"}     (approval denied)
                 → 401 (auth failed — no details)
                 → 503 {"error":"studio not connected"}

GET  /v1/health  → {"status":"ok","studio_connected":true,"pending_approval":false}
GET  /v1/tools   → cached tools/list from Studio (auth required)
```

- `studio_id`: bridge auto-resolves when exactly one Studio connected; explicit only if multiple.
- `screen_capture` returns image data — forward as-is; agent must throttle (vision token cost + tunnel bandwidth).
- Large outputs (`search_game_tree`, `inspect_instance`): agent must use depth limits; bridge may truncate later if needed.

---

## 10. Runtime UX — what you see when you run it

### 10.1 Prerequisites (drastically simplified by ephemeral tunnel)
1. Latest Roblox Studio, run once, enable MCP (Assistant → `…` → Manage MCP Servers → Enable Studio as MCP server).
2. Download `bridge.exe` from GitHub Releases. **That's it.** No Cloudflare account, no domain, no dashboard. First run prompts to download `cloudflared.exe` automatically.

### 10.2 Screen 1 — Startup checks
```
┌─ Roblox MCP Bridge ─────────────────────────────┐
│ Checking prerequisites...                       │
│  ✓ config.yaml found (generated)                │
│  ✓ %LOCALAPPDATA%\Roblox\mcp.bat found          │
│  ✓ port 8787 free                               │
│  ✓ no other instance running                    │
│  ✗ cloudflared not found                        │
│    Download cloudflared.exe now? [Y/N]          │
└─────────────────────────────────────────────────┘
```
If cloudflared is missing and user says Y: progress bar (`Downloading cloudflared... 45%`), then continue. Every other failure gets a plain-English fix (e.g. `✗ mcp.bat not found → open Roblox Studio once, then restart`).

### 10.3 Screen 2 — Update check (brief)
```
│  ✓ bridge v0.1.0 (latest)                       │
```
or
```
│  ↑ bridge v0.2.0 available — install now? [Y/N] │
```
Never blocks startup if the check fails (offline → skip silently, note in log).

### 10.4 Screen 3 — Tunnel starting
```
┌─ Roblox MCP Bridge ─────────────────────────────┐
│ Tunnel: starting cloudflared...                 │
│ Public URL: https://random-words.trycloudflare.com │
│  ↑ copy this + token into Arena                 │
│  (URL changes every run — paste it fresh)       │
└─────────────────────────────────────────────────┘
```
cloudflared runs headless (child process, pipes captured, no second terminal). URL parsed from its output and shown prominently.

### 10.5 Screen 4 — Waiting for Studio
```
┌─ Roblox MCP Bridge ─────────────────────────────┐
│ Studio: ○ waiting for connection...             │
│  Open Roblox Studio, enable the MCP server,     │
│  then open a place.                             │
│  Tip: the agent can also open places for you.   │
└─────────────────────────────────────────────────┘
```
App waits/retries the MCP handshake; never crashes. On connect: header flips to `● connected (1 instance: MyGame)`.

### 10.6 Screen 5 — Main idle (90% of the time)
```
┌─ Roblox MCP Bridge ─────────────────────────────┐
│ Studio ● MyGame        Client ○ none            │
│ Tunnel ● https://xxx.trycloudflare.com          │
│ Policy: read=allow edit=ask generate=ask ...    │
├─ Pending approval ──────────────────────────────┤
│  (none)                                         │
├─ Audit log ─────────────────────────────────────┤
│ 09:02:11  Studio connected                      │
│ 09:03:40  REJECT auth x2                        │
│ 09:04:02  Client connected                      │
└─ [y] approve [n] deny [p] policy [?] help [q] quit ┘
```
Never shows the local token (fingerprint at most, e.g. `token: a3f9…c21e`).

### 10.7 Screen 6 — Approval pending
```
├─ Pending approval (expires in 47s) ─────────────┤
│ Tool: multi_edit                                │
│ game.ServerScriptService.ShopServer             │
│ ┌─ diff ─────────────────────────────────────┐  │
│ │ - local PRICE = 100                        │  │
│ │ + local PRICE = 150                        │  │
│ └────────────────────────────────────────────┘  │
│ [Y] Approve    [N] Deny                         │
```
While executing: spinner + elapsed (`Executing execute_luau... 3.2s`), then result in audit log. App beeps/flashes on new pending approval.

### 10.8 Screen 7 — Policy / config editing (`p`)
Matrix of categories × (Allow / Ask / Deny), arrows to move, `Enter` to cycle, `s` to save to YAML, `Esc` to close. Plus direct editing of config values (timeout, port) — user decision: **both manual YAML edit and in-app editing**. Flipping anything to Allow shows `⚠` in header.

### 10.9 How the Arena agent connects
1. User pastes into chat: ephemeral tunnel URL + local token (two things now, not three — no Access secrets).
2. Agent `curl GET /v1/health` with `Authorization: Bearer <token>` → TUI flips `Client ○ none` → `Client ● Arena agent`.
3. Agent calls `tools/list`, `list_roblox_studios`, then works. Every `ask` tool = popup on user's screen.

### 10.10 Realistic timeline
```
09:00  double-click bridge.exe → checks pass → prompts cloudflared download (first run only)
09:01  cloudflared spawns headless → URL shown
09:02  open Studio + place → bridge detects it
09:03  user pastes URL + token into Arena
09:04  agent health-check → Client ● in TUI
09:05  agent reads a script (auto-allow, logged)
09:06  agent proposes edit → popup → user approves
09:07  agent playtests → user approves session once
```

### 10.11 Failure UX
- **Studio closes mid-session:** header red, pending approvals auto-deny, app keeps retrying.
- **Tunnel dies / restarts:** new URL → user must re-paste into Arena. TUI makes this obvious ("Tunnel restarted — new URL, paste it into Arena").
- **Port in use / MCP handshake fails / `mcp.bat` exits:** each gets its own message + fix hint.
- **Double-click vs terminal:** double-click opens a console (works, but closing the window kills the app). Terminal run is better for logs. Windows Terminal recommended. Single terminal only — cloudflared is headless inside the app.

---

## 11. Open questions / spikes / decisions pending

### Resolved in round 2 (2026-12-15)
- ~~Q1 Cloudflare header spike~~ → **Moot.** Ephemeral tunnel = no Access = no headers to spike. Delegated to us; resolved by Q2.
- ~~Q2 cloudflared spawning~~ → **Bridge spawns it headlessly.** One terminal only.
- ~~Q3 setup wizard vs manual~~ → **Both.** Manual YAML edit + direct in-app editing.
- ~~Q4 start.bat~~ → **Not needed.** Single `.exe` is the launcher; prompts to download cloudflared if missing.
- ~~Q5 read-only policy~~ → **Defaults preset:** most stuff auto-runs, sensitive subset asks. Exact split to refine (§7.1).
- ~~Q7 timeouts~~ → **Delegated to us:** 30s default, 120s `generate_*`, 30s `screen_capture`.
- ~~Q8 config format~~ → **YAML** for the whole app (MCP JSON-RPC stays JSON).
- ~~Q9 license~~ → **MIT.**
- ~~Q10 Cloudflare CLI scripting~~ → **Moot.** Ephemeral = no login, no CLI setup needed.
- ~~Q11 updates~~ → **App checks GitHub Releases, prompts to install.** Never silent.

### Still open
- [ ] **Q6 TUI keybindings** — user: "ill discuss soon." Draft: `y` approve, `n` deny, `p` policy, `s` save, `?` help, `q` quit, arrows navigate.
- [ ] **Exact default policy split** (§7.1) — which tools auto vs ask by default. User said "most wont need to be asked" — tune together.
- [ ] **cloudflared checksum verification** — Cloudflare publishes checksums; verify on download if feasible within minimal deps.
- [ ] **Self-update flow detail** — rename-spawn-exit vs download-and-instruct-manual-replace. Decide during implementation.
- [ ] **Audit log format** — JSON lines (easy append) vs YAML (user's YAML preference). Config/policy = YAML for sure; audit log TBD.
- [ ] **User's "still more to talk about"** — pending their next round (likely: update flow details, download prompt UX, keybindings).

---

## 12. Decision log

| # | Decision | Choice | Date |
|---|---|---|---|
| 1 | Overall architecture | Arena → Cloudflare Tunnel → Rust bridge → Studio MCP (stdio) | 2026-12-15 |
| 2 | Scope of agent work | All of it: scripts, building, generation, playtesting | 2026-12-15 |
| 3 | Process | Design together, think before shipping | 2026-12-15 |
| 4 | Permissions | Defaults: most auto-run, sensitive subset asks. Customizable (YAML + live TUI) | 2026-12-15 |
| 5 | Session model | Single session (one user/PC/token) | 2026-12-15 |
| 6 | Language/platform | Rust, Windows-only | 2026-12-15 |
| 7 | Dependencies | Minimal (~7 crates incl. serde_yaml + ureq) | 2026-12-15 |
| 8 | UI | TUI only, no GUI | 2026-12-15 |
| 9 | TUI framework | **ratatui** (+ crossterm) | 2026-12-15 |
| 10 | Policy customization | **Both**: YAML config defaults + live TUI overrides | 2026-12-15 |
| 11 | Auth | Local bridge token in Rust. Access layer dropped (ephemeral tunnel) | 2026-12-15 |
| 12 | Bridge protocol | REST wrapper (`POST /v1/call`) for v1 | 2026-12-15 |
| 13 | Security priority | Highest; tunnel treated as most attacked surface | 2026-12-15 |
| 14 | Notes | Keep this living doc updated every session (context-loss insurance) | 2026-12-15 |
| 15 | Tunnel type | **Ephemeral cloudflared (quick tunnel), no login** — replaces named tunnel + Access | 2026-12-15 |
| 16 | Tunnel lifecycle | **Bridge spawns cloudflared headlessly**; one terminal only | 2026-12-15 |
| 17 | Config editing | **Both**: manual YAML edit + direct in-app editing | 2026-12-15 |
| 18 | Distribution | **Single standalone `.exe`**; app prompts to download cloudflared (not bundled) | 2026-12-15 |
| 19 | Config format | **YAML** for whole app (MCP JSON-RPC stays JSON) | 2026-12-15 |
| 20 | License | **MIT** | 2026-12-15 |
| 21 | Updates | **App checks GitHub Releases, prompts user to install** (never silent) | 2026-12-15 |
| 22 | Timeouts | Delegated to us: 30s default, 120s generate, 30s capture | 2026-12-15 |
| 23 | Code philosophy | Modular, clean, no dependency mess, strictly type checked + validated, red/blue teamed, scalable (20-file test) | 2026-12-15 |
| 24 | UI philosophy | No AI slop, no emdashes, no AI feeling, consistent + professional (researched) | 2026-12-15 |
| 25 | Research habit | Search online always, even when the question is vague | 2026-12-15 |
| 26 | Reference TUIs | Helix + gitui style (calm, modal, keyboard-first, panel layout) | 2026-12-15 |
| 27 | UI density | Calm + dense hybrid (calm idle, dense detail when active/on demand) | 2026-12-15 |
| 28 | Default policy | **Balanced**: reads/search auto-run; edits, generation, place ops, playtest start ask | 2026-12-15 |
| 29 | Audience / tone | **Open source, friendly**: helpful errors with fix hints, onboarding, plain English | 2026-12-15 |

---

## 13. Session history (append as we go)

### 2026-12-15 — Session 1
- User asked if Roblox Studio MCP is real → researched online, summarized built-in server (replaces archived standalone).
- User shared architecture sketch (Arena ↔ tunnel ↔ our app ↔ Studio) → assessed feasibility, verified sandbox outbound internet works.
- Discussed alternatives (REST vs MCP-over-HTTP vs relay vs plugin), statefulness, long tools, huge outputs, trust/approval, mock testing.
- User answers: all-of-it scope, design together, mostly-approval customizable, single session. Flagged tunnel hammering / attack surface as top concern → 5-layer defense-in-depth + approval-as-strongest-layer discussion.
- User constraints: open source on GitHub, Rust, Windows-only, minimal deps, TUI no GUI → crate list, thread architecture, TUI-as-security discussion.
- User decisions: ratatui; policy = both (config + live); auth = both layers.
- User asked for runtime walkthrough ("when you run it, what do you see, how do you connect") → full screen-by-screen UX + onboarding/failure/distribution tackling list.
- User asked to note everything richly in case of context loss → DESIGN.md created.
- User asked for the open questions list → presented Q1–Q11 with recommendations.

### 2026-12-15 — Session 1, round 2
- User answered Q1–Q11:
  - Q1 (header spike): up to us → moot after Q2.
  - Q2 (cloudflared): **bridge spawns it headlessly, one terminal only, ephemeral (no login).** Major pivot — removes Access layer, simplifies onboarding to zero.
  - Q3 (config editing): **both** manual + in-app.
  - Q4 (launcher): **single `.exe` does everything**; prompts to download cloudflared (not bundled).
  - Q5 (defaults): **most stuff auto-runs**, sensitive subset asks. Exact split TBD.
  - Q6 (keybindings): user will discuss soon.
  - Q7 (timeouts): up to us.
  - Q8 (format): **YAML for whole app** (JSON-RPC stays JSON).
  - Q9 (license): **MIT.**
  - Q10 (Cloudflare CLI): already answered by ephemeral choice.
  - Q11 (updates): **app checks GitHub Releases, prompts to install.**
- User: "still more to talk about." → next round pending.

---

## 14. Philosophy

User-stated philosophy (2026-12-15, verbatim core, expanded with research):

> **Code wise:** modular. clean. no dependency mess. strictly type checked and validated. red teamed and blue teamed. scalable. if adding a feature requires you to change 20 other files then that is very bad.
>
> **UI wise:** no ai slop. no emdashes. no ai feeling in the app. consistent and professional. (research online on how so.)
>
> **Tip:** search online on the web always. its vague i know. but it helps alot.

Research done 2026-12-15 to ground this:
- Ratatui/TUI best practices: separate state/update/draw, thin TUI layer, single state struct, message-driven events, pure draw, consistent bindings, restore terminal on all exits. Sources: https://sempervent.github.io/best-practices/rust/tui-applications/ , https://agent-skills.md/skills/bjornmelin/dev-skills/rust-tui-ratatui , https://docs.rs/ratatui/latest/ratatui/index.html
- TUI visual design: information architecture first, design in cells, fewer treatments consistently, calm defaults, intentional degradation (no-color, narrow, ASCII), hierarchy via placement/spacing/grouping before color, one border family, semantic color roles, never color alone. Sources: https://agent-skills.md/skills/josiahsiegel/claude-plugin-marketplace/tui-visual-design , https://hyperbliss.tech/blog/2026.04.04_terminal-renaissance/ , https://github.com/vulcanshen/terminu
- Rust clean architecture: parse don't validate, make invalid states unrepresentable, newtypes, enums over bools/strings, builders, must_use, no panic for bad input, validate at boundary then trust types inside, strict at boundary flat inside (erase generics after check). Sources: https://github.com/microsoft/RustTraining/blob/main/rust-patterns-book/src/ch15-crate-architecture-and-api-design.md , https://skills-hub.ai/skills/beautifulrust-rust-best-practices , https://edvong.com/stop-generic-type-explosion/
- Anti AI slop: slop is a choice made by reflex, not a color/font. Test: could it be pasted into an unrelated product unchanged? If yes, suspect. Use proximity before containers, hierarchy before labels, define a compact system (type roles, spacing, palette, borders) before polishing, name every decorative choice and delete if it carries no meaning. Sources: https://www.ui-skills.com/skills/mengto/no-ai-design-slop , https://capitalandcompute.net/blog/fix-ai-slop-design/ , https://github.com/funboy322/avoid-ai-design , https://medium.com/design-bootcamp/how-to-stop-your-frontend-looking-ai-generated-efbb9681a6a2

### 14.1 Code philosophy (concrete rules)

**Modular.**
- One module, one concern. Proposed modules: `main` (wiring only), `config` (YAML load/save/validate), `policy` (tiers + decisions), `mcp` (stdio client + handshake), `bridge` (HTTP server + auth + routing), `tunnel` (cloudflared spawn/parse/liveness), `tui` (state/update/draw only), `audit` (logging), `updater` (GitHub check + download), `error` (single error enum). No module reaches into another's internals; they talk via typed messages/channels.
- Thin TUI layer: business logic (load/save, validation, policy) lives outside `tui`. Draw is pure: state -> frame, no I/O, no mutation in render.

**Clean.**
- `cargo fmt` + `clippy` with warnings denied in CI. Readable names, comments explain *why* not *what*. No magic numbers (named consts for timeouts, ports, limits). No dead code, no commented-out blocks.

**No dependency mess.**
- ~7 crates max, each justified in README. Pin versions, commit `Cargo.lock`. Run `cargo audit` / `cargo deny` in CI. No duplicate crates doing the same job. No transitive bloat (check with `cargo tree`). If a dep pulls in 50 transitive crates for one feature, reject it.

**Strictly type checked and validated.**
- Parse, don't validate: raw strings/JSON/YAML enter at the boundary, get parsed via `TryFrom`/`FromStr` into validated types (e.g. `Port`, `Token`, `ToolName`, `PolicyTier`), then the type system guarantees validity inside. Never re-validate deep in logic.
- Enums over bools and stringly-typed values (`PolicyTier::Allow/Ask/Deny`, not `bool` flags or `"ask"` strings scattered in matches).
- Newtypes for semantic distinctions (`StudioId`, `DurationMs`) so they cannot be mixed up.
- `#[must_use]` on pure functions and error types. No `unwrap`/`expect` on any path reachable by external input (HTTP, MCP, config, cloudflared output, GitHub API). Panic = bug only, never control flow for bad input. Terminal restore must run on panic too (Drop guard).
- Validate at every boundary: HTTP request shape/size, MCP tool name + arguments, YAML config schema, cloudflared URL parse, GitHub release JSON. Fail closed on any validation error.

**Red teamed and blue teamed.**
- Red team (attack ourselves): token brute force, hammering/flooding, prompt injection via place content, SSRF via `upload_image`/`http_get`, malicious config, fake cloudflared output, update spoofing, approval queue flooding, malformed JSON-RPC. Write these as tests / mock attacker clients.
- Blue team (defend): constant-time token compare, rate limiting, size limits, generic errors, audit log, fail-closed approval, Job Object cleanup, HTTPS-only downloads from official sources. Document the threat model in `SECURITY.md`. Every red-team finding becomes a blue-team test.

**Scalable (the 20-file test).**
- Adding a feature should touch 1-2 files, not 20. Achieved by: policy as *data* (YAML tiers), not hardcoded `if tool == X` branches everywhere; MCP forwarding is generic (new Roblox tools work with zero bridge changes); TUI state is a single struct with explicit actions; config-driven behavior over code branches. If a PR touches 20 files for one feature, that's an architecture smell — stop and refactor the boundary.

### 14.2 UI philosophy (concrete rules)

**No AI slop.**
- Slop = a choice made by reflex that could be pasted into any product unchanged. Test every visual/copy choice: "would I have done this for any similar app? If yes, it's a default — revise it."
- Banned in TUI: default blue/purple gradients, glass/glow effects, emoji spam, every panel boxed in heavy borders, pulsing dots, fade/slide animations on everything, filler copy ("Elevate your workflow", "Get Started", invented metrics), three identical cards, rounded-everything card kit.
- For a TUI specifically: no decorative borders everywhere, no meaningless icons, no animation for its own sake. Motion only for state changes (spinner while executing, countdown on approval).

**No emdashes.**
- Hard rule for all app copy: README, TUI text, error messages, comments, commit messages. Use full stops, colons, or hyphens. This is one of the fastest machine-written tells, so we simply do not use them. (Note: this rule is for the app's text; design docs may need them for readability, but shipped copy never has them.)

**No AI feeling.**
- Human-written, plain English, concise. Name what a button/key does ("Approve edit" not "Submit"). No marketing fluff, no "seamless", "leverage", "delve", "unlock". Sentence case everywhere (headings, labels, buttons). No Title Case On Every Word. No italics for emphasis (one weight step up instead). Copy sounds like a developer tool written by a developer, not a landing page.

**Consistent and professional (how, from research).**
- **Information architecture first:** decide what the user must notice first (pending approval, Studio/tunnel status), what is secondary (audit log), what is hidden until requested (policy, help). One screen, fixed panels, spatial consistency: panels never move, so users navigate by location memory.
- **Design in cells:** every decision consumes fixed-width cells. One border family for the whole app (single-line, plain). One spacing scale (0, 1, 2, 4 cells). No random padding.
- **Fewer treatments, consistently:** one heading system (title > section > label > hint > status), bold for headings/important values only, dim for optional hints only (never required text), predictable casing and punctuation.
- **Hierarchy before color:** placement, spacing, grouping, labels, alignment, weight, *then* color. Color carries meaning (semantic roles: success/warning/error/info/muted/selected/focused), never decoration. Never encode meaning by color alone: pair with words/symbols (`●`/`○`, `✓`/`✗`, `⚠`, "Error:").
- **Calm defaults:** high-intensity color, heavy borders, inverse video, animation highlight *state changes or actions*, not every element. Idle screen should feel quiet; pending approval should feel loud.
- **Progressive disclosure:** footer shows 3-5 key keys always; `?` help overlay shows full bindings on demand; policy pane on demand. No wall of shortcuts on the main screen.
- **Keyboard-first, discoverable:** one consistent scheme (`y`/`n`, `p`, `?`, `q`, arrows/jk, `Esc` closes one layer at a time, never quits). Every action produces visible feedback. Destructive actions get calm confirmation with safe defaults.
- **Intentional degradation:** must still work in no-color, narrow terminal, and Windows Terminal defaults. Usable at 16 colors, beautiful at true color. Test at fixed sizes.
- **Errors are actionable:** "mcp.bat not found. Open Roblox Studio once, then restart." not "Error 1". Validation near the field, with a correction path.
- **System over one-offs:** define semantic styles once (consts in code), reuse everywhere. No hex/RGB values scattered in render code. If a style is used once, question whether it earns its place.

### 14.2b Reference style + density + audience (confirmed 2026-12-15)

- **Reference TUIs: Helix + gitui.** Helix brings calm, modal, keyboard-first minimalism and discoverable help. Gitui brings panel layout (navigate / work / inspect), spatial consistency, and clean keyboard navigation. Combined target: a calm, modal, keyboard-first app with fixed panels that never move, overlays for policy/help/approval, and vim-like keys (`j/k`, `?`, `Esc` closes one layer, `q` quits).
- **Density: calm + dense hybrid.** Calm when idle (few panels, whitespace, progressive disclosure), dense detail appears when something is pending/executing or on demand (policy pane, full audit log, diff view). Not a wall of metrics at rest; not so minimal that status is hidden.
- **Audience: open source, friendly.** New users in mind. Plain English copy, helpful errors that always include a fix hint, onboarding prompts on first run, discoverable help. Terse where possible, friendly where it matters (errors, first run, empty states). This overrides a pure power-user terse tone.

### 14.3 App philosophy (the through-line)

- One exe, one terminal, zero setup friction. Friction is the enemy of security: if setup is hard, users disable auth.
- Secure by default, permissive by choice. Defaults protect the sensitive subset; loosening is deliberate, visible (`⚠`), and logged.
- Human in the loop for irreversible actions. Agent proposes, human disposes.
- Fail closed. Timeout, error, disconnect, missing TUI: deny.
- Local-first. Config and audit log stay on the PC. Nothing phones home except the opt-in update check and cloudflared download.
- Ephemeral by design. URL and token rotate; no persistent public endpoint, no account.
- Agent is powerful but untrusted. Treat every Arena request as hostile until authenticated, validated, and (where required) approved.
- Honest UI. Show hammering, show overrides, show what the agent did. No silent magic.

---

### 2026-12-15: Clarification answers and interpretation boundaries

Confirmed answers:
- Visual references: "something around helix and gitui style".
- Density: "something around calm and dense".
- Default policy: Balanced. Reads/search auto-run; edits, generation, place operations, and playtest start ask.
- Audience/tone: Open source, friendly. Helpful errors with fix hints, onboarding prompts, plain English.

Interpretation boundaries:
- These references establish a direction, not approval of a specific layout, modal interaction model, or vim keybindings. Exact bindings remain open. All bindings mentioned above are proposals.
- The calm/dense interpretation is compact useful information with breathing room and detail on demand. No final screen design has been approved.
- Balanced settles the broad permission categories, not every individual tool or a bundled playtest grant. Starting a playtest does NOT implicitly authorize arbitrary Client/Server Luau execution. Session-scoped approval grants are rejected by the user. Broader authorization belongs exclusively in explicit tool-policy settings. Unknown/new tools must not auto-run just because generic forwarding supports them.
- Module boundaries, crate budgets, and style rules above are assistant proposals unless explicitly attributed to the user. No arbitrary hard cap on crate count or transitive dependencies is confirmed. Judge dependency maintenance, security, features, and actual cost rather than a count alone.
- The 20-file test is a coupling warning, not a hard file-count quota. Tests, docs, and intentional cross-cutting security changes may legitimately touch several files.
- Compile-time types do not validate arbitrary remote input. Runtime schema and semantic checks remain necessary at trust boundaries; authorization and current policy must be checked at dispatch time too.
- Red/blue-team items are a planned verification process, not completed testing or an independent security audit.
- No em dashes in authored app copy. Do not infer exceptions from earlier drafting. Existing draft punctuation can be normalized before publication.
- Network disclosure must accurately describe the tunnel, agent calls, Studio tools that access external services, downloads, and update checks. The earlier "nothing phones home except" sentence is too broad; update checks are automatic checks with installation prompted per the user's decision, not confirmed opt-in checks.

*Next step: remaining interaction/security questions if useful, then a concrete TUI layout proposal. Exact keybindings and individual-tool policy mapping remain open. No implementation until the user says go.*


### Approval semantics: confirmed by user

- User: "approve the exact request only. the other option is essentially just a permission edit for the tool settings".
- An approval authorizes one exact pending request, not a tool, category, playtest, batch, or session. No "always allow" or "allow for session" action in the approval prompt.
- Bind the decision to the immutable request identity, tool, arguments, and resolved Studio target shown for review. A changed request requires a fresh decision; approval cannot be reused for a retry.
- Broader authorization is a separate, explicit tool-settings/policy edit through the existing YAML or TUI settings path, not a side effect of approval.
- This supersedes earlier proposals for session-scoped playtest/input/execute approvals.
- Next discussion: exact keybindings and concrete screen layout; per-tool default mapping remains unfinished. No implementation yet.

### UI clarification: deterministic utility, not conversational software

User: "i hope we actually arent going for the ai feeling in the app. if the program talks back then its proof that its wrong".

- The bridge is a conventional developer utility, not an AI assistant or chat client. No conversational replies, chat transcript, persona, typing responses, or natural-language command interpretation.
- Friendly means clear labels, understandable errors, and useful recovery instructions, not a program speaking conversationally to the user.
- Status, errors, confirmations, and approval details remain ordinary interface elements, not messages from a character. Example: `Tunnel connected`, not `I've connected your tunnel for you!`.
- A slash command palette was proposed, not yet explicitly approved. If included, it is deterministic action navigation: `/policy` opens permissions; `/logs` opens the log; unknown commands produce a compact validation state. It does not answer the user, generate prose, or create a transcript.
- The AI operates through the bridge externally. The bridge itself has no conversational UI.

### Agent ergonomics: proposal for discussion, not implementation approval

User asks how to make the bridge easier for fallible agents, specifically nonexistent tools and wrong parameters.

Proposed principles:
- Discover, validate, execute, explain. Use the connected Studio MCP tools/list as the source of truth for tool names and input schemas. Do not maintain an invented parallel tool catalog.
- Authenticated discovery should expose exact names, descriptions, input schemas, current Allow/Ask/Deny policy, and catalog revision. Full discovery plus single-tool lookup can avoid repeatedly returning the entire catalog.
- Validate request structure and arguments before displaying an approval or forwarding to Studio. Return bounded structured field errors: code, path, expected shape/enum, received type, corrective next step, execution state. Wrong tool names may receive bounded suggestions from the actual catalog, never automatic fuzzy dispatch.
- Never silently rename parameters, coerce values, drop unknown parameters, choose an ambiguous Studio target, or substitute a different tool. Honor the tool's schema for extensible objects; strict bridge envelopes and documented tool-specific checks must not contradict advertised schemas.
- JSON Schema runtime validation is required in addition to Rust typing. Evaluate a maintained validator and its schema-dialect support instead of inventing a partial general-purpose validator to meet an arbitrary dependency count. Disable network ref resolution and bound validation resources. Unsupported schemas fail clearly, never claim successful validation.
- Distinguish not_dispatched, pending_approval, executing, completed, and outcome_unknown. A timeout or lost response is not proof that a write did not happen. Upstream tool failure may have partial effects.
- Request IDs/status lookup and idempotency are proposed for safe network recovery: same key and same payload returns the existing request, not a second execution; changed payload conflicts. This is retrieval of one request, not reuse of approval for a new request. Retention, restart behavior, and implementation scope remain to design.
- Separate approval denial from correctable validation. Denial must not recommend retrying, renaming, or using Luau to bypass the denied action.
- Bounded outputs with explicit truncation/continuation; preserve upstream error distinction and content types, including images. Treat returned Studio content as untrusted data, not bridge instructions.
- Provide a compact connection/bootstrap snippet with discovery/call examples and rules against blind retries. This helps but cannot guarantee model compliance.
- Mock-agent tests: invented tool, wrong type, missing field, extra field, stale catalog, ambiguous target, lost response after write, denial followed by rephrased request.

Research: official MCP tools specification describes tools/list, inputSchema, validation, and actionable errors for model correction: https://modelcontextprotocol.io/specification/2025-11-25/server/tools . Error representation depends on the negotiated upstream MCP version; the custom HTTP bridge may use its own stable error envelope without misrepresenting it as an MCP protocol requirement.

### Exact-request refusal with an optional note: confirmed

User: "by the way for tools with ask you can also refuse with a note back to the agent".

- For a tool configured as Ask, the local user can refuse the exact pending request and optionally attach a note for the agent.
- Keep the TUI conventional: a Reject action with an optional reason field, not a chat interface. Plain rejection remains available without entering a note.
- Return a structured denial identifying the request, with a distinct user-note field when provided. The refused request is not dispatched to Studio.
- The note does not edit tool permissions, approve a revised request, or authorize a substitute tool. Any subsequent request follows normal validation, policy, and exact-request approval.
- Distinguish user-provided refusal notes from upstream Studio/tool content. Bound note length and safely render terminal control characters in all displayed external text.
- Exact keys and whether the reason field is inline or an overlay remain open.

### Project name: confirmed

- Name: **Studio Tool Relay**.
- User is creating the repository. No implementation authorized yet.

### Agent-oriented repository documentation: confirmed requirement

User: "in the end. we will be documenting the whole repository. specifically for agents. so basically a wiki for the agents".

- Deliver comprehensive repository documentation designed for agents to navigate, understand, modify, test, and operate the project reliably.
- Document actual implemented behavior rather than presenting design proposals as working features. Documentation is part of the final deliverable; keep it aligned as implementation evolves.
- Proposed structure, not yet finalized: a short root AGENTS.md entry point linking to focused repository-local docs for architecture/module map, developer setup and commands, runtime request lifecycle, API/schema/error contract, policy and approval invariants, TUI action structure, security/trust boundaries, testing, and feature-extension recipes.
- Explicitly distinguish contributor-agent documentation from runtime-agent connection/use documentation.
- Include known limitations, failure recovery, and verified test/build commands. Examples must match real tool schemas and actual endpoints.
- Do not duplicate mutable contracts unnecessarily. Link to authoritative schemas/config definitions/tests, and add documentation checks where practical.
- A GitHub-hosted Wiki is not yet requested or selected; repository-local Markdown is a proposal for a versioned agent wiki.

### Visual refinement: alive, restrained, not monochrome

User: "try to not make the app feel dead. so use colors. use unicode symbols. at the same time dont make it a christmas tree".

Confirmed direction:
- Use color and Unicode symbols intentionally. Calm/professional does not mean lifeless or monochrome.
- Keep a coherent restrained palette: a primary accent for focus/selection, neutral text/surfaces, and semantic status colors used where relevant. Exact colors remain to review in the layout proposal.
- Use a small consistent Unicode vocabulary for status, disclosure, selection, and progress. Symbols reinforce labels rather than replace meaning; avoid emoji decoration and excessive badges/borders.
- Reserve the strongest contrast for the active selection, pending approval, and errors. Do not color every row or panel independently.
- Real activity can have a compact progress indicator; idle state stays still. No fake activity or conversational personality.
- Preserve readable terminal-theme contrast, no-color usability, and fallback symbols where Unicode rendering is unreliable. Do not require a patched icon font.
- This refines the earlier calm UI guidance: intentional visual life, not a Christmas tree. No implementation authorized.

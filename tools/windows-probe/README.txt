Studio Tool Relay - Windows discovery probe

Purpose
  Connect to the official Roblox Studio MCP server and discover tool schemas.
  Zero tools/call requests. No project changes, playtests, uploads, or publishing.
  Not the complete Studio Tool Relay application.

Requirements
  Windows 10/11 x64, an updated Roblox Studio, and an ordinary writable folder.
  Rust, Git, cloudflared, administrator access, and an Arena token are NOT needed.
  The Studio MCP server must be enabled and its official mcp.bat must exist at
  %LOCALAPPDATA%\Roblox\mcp.bat. The probe starts that official local command.

Steps
  1. Extract the entire ZIP to a writable folder. Do not run inside the ZIP.
  2. Open a new empty Baseplate in Studio, not an important project.
  3. Assistant > ... > Manage MCP Servers > Enable Studio as MCP server.
     If those settings differ in your Studio version, send a screenshot rather
     than changing unrelated settings.
  4. Double-click run-test.cmd and press a key when ready.
  5. Wait for the result. Initialization and discovery have bounded timeouts.
  6. Review studio-probe.yaml and studio-probe-errors.txt, then send both back.
     A failed run may have an empty YAML file; the error file still matters.

The report contains the supported negotiated protocol, a zero call count,
schema-profile compatibility, and the discovered tools/descriptions/schemas.
It does not enumerate/read your project's source, instances, or credentials.
Server-provided descriptions can still contain environment-specific information.
Review before sharing. The client disconnects when the test finishes.

This is a new, unsigned developer test binary. Windows may show an unknown-
publisher or reputation warning. Do not disable Defender or other protection.
If it is blocked or you are unsure, send the warning details instead.
SHA256SUMS.txt records artifact integrity, not a publisher signature.

Source: https://github.com/goldggs/Studio-Tool-Relay
Probe: examples/probe_studio.rs
Launcher: tools/windows-probe/run-test.cmd

No cloud tunnel is started. This does not test remote connectivity or actual
Studio tool execution. You can delete the extracted folder when finished.

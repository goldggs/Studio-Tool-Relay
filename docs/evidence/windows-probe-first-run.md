# First user-run Windows Studio probe

The user returned the two output files from the Windows x64 package built at
commit 2795b3a (workflow 49757747790). No Studio tool calls were made.

Observed:

```text
studio-probe-errors.txt:
Error: "MCP discovery failed: FrameLimit"

studio-probe.yaml: empty
```

Interpretation:

- The official Windows MCP process started and initialization passed the client's
  pinned protocol and tools-capability checks. Discovery was attempted afterwards.
- A discovery-phase incoming frame exceeded the old 64 KiB transport bound.
- No tool inventory was parsed or written, so inventory/schema compatibility and
  content behavior are still unverified. The exact wire size is unknown.
- The empty YAML is expected for this failure: the original probe writes its report
  only after successful discovery. It is not evidence of an incorrect user setup.

Correction in implementation commit c321d8c: allow a bounded 2 MiB incoming frame specifically
while awaiting tools/list, retaining the ordinary 64 KiB limit for initialization,
calls, idle traffic and outbound frames. The continuously waiting reader observes
limit changes after reads, rather than snapshotting the old cap before it blocks.
Reader event count stays bounded; worst-case queued raw JSON byte volume increases
up to 32 MiB during discovery (16 frames of 2 MiB), plus parsed representation,
clones and allocator overhead. This is not a formal heap quota. Catalog validation
still applies its separate 1 MiB normalized catalog and per-schema limits.

Regression tests cover a valid catalog over 64 KiB, repeated discovery, restoration
of the ordinary call limit and rejection above 2 MiB. The next probe also reports
catalog bytes/count and a typed schema-profile failure rather than only a boolean.
Local formatting, all 59 integration tests and Clippy passed. Both Windows and
Linux CI passed: https://github.com/goldggs/Studio-Tool-Relay/actions/runs/49760756501 .
The replacement package was downloaded from that Windows CI artifact and its
source commit and all included checksums verified. Executable SHA-256:
`bc0521950ff217645a3ed581ae0f3adec4afe86c7d246abb2396dd95ae201c1a`.
This verifies the replacement build, not real Studio discovery. Do not mark the
live Windows discovery gate passed until the user returns a successful report.

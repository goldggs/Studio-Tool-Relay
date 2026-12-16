# Live Windows Studio content verification passed

User ran registration-aware verification package v2 (implementation 11324d6) and
returned the privacy-minimized summary plus private raw responses and a JPEG. The
raw files, Studio ID, place identity and project hierarchy are not committed.
The user explicitly confirmed the test worked.

## Observed evidence

| Check | Result |
| --- | --- |
| MCP initialize/protocol | 2025-11-25 |
| Discovered tools/profile | 47; full catalog accepted |
| Registration | 1 Studio, after 3 enumeration attempts over 1104 ms |
| list_roblox_studios | Successful text block with 1 actual entry |
| get_studio_state | Successful text block reporting Edit mode / Edit DataModel |
| search_game_tree | Successful text block containing parseable JSON, 11 hierarchy entries |
| screen_capture | Explicit consent true; successful inline image block, image/jpeg |
| JPEG | 47133 decoded bytes, 1072 x 314 pixels |
| Image hash | 1994066f9a53a35f82a130ea898e0ab5281911dd4e3c04d217ac69cd430891c8 |
| Tunnel | null / not run in this report |

The assistant independently parsed the returned files locally, confirmed isError
was false for all stages, parsed the hierarchy text as JSON, checked the actual
Studio count and Edit state, decoded the inline image with strict base64, matched
it byte-for-byte against the uploaded JPEG, matched its size/SHA-256 against the
summary, and used Pillow to verify the JPEG and its dimensions. Pillow is only a
sandbox inspection tool, not a project dependency. The uploaded image is viewable.

The repeated enumeration supports delayed registration in this successful run:
the harness only repeats on a successful well-formed empty array. It does not
prove every earlier empty-list occurrence had the same cause, or that saved places
are required. No authentication flags or settings were weakened by the harness.

## Scope and gate decision

The Phase 0 live Windows startup/initialize/discovery/schema and representative
text/image-content gate is **passed** for this deliberate local test. No source
reads, edits, Luau execution, playtests, saves, uploads/publishing, input simulation
or Open Cloud calls were made. This does not verify every discovered tool, large
image edge cases, production launcher/process cleanup or the eventual public API.

Phase 1 remains complete under its supported mock-backed profile. Phase 0 still
requires a successful authenticated Arena-to-user temporary-tunnel round trip and
post-stop unavailability/cleanup observation. The returned tunnel:null is not a
pass or a failure; the user has not run that portion in this report.

Use menu 2 of the same package for the independent synthetic-only tunnel. It does
not require Studio or a new build. The user shares arena-connection.json while the
window stays open. Follow ../verification.md; do not commit the connection file,
its token/URL, or any private user upload. Record independent remote status/nonce
checks and the later post-stop check without those connection secrets.


## Subsequent tunnel closure

The independent tunnel-only run and Arena checks subsequently passed 401/401/200
with exact marker verification, followed by user_stopped/empty error output and
HTTP 530 after stop. See [tunnel evidence](tunnel-roundtrip.md). Phase 0 is now
closed; the pending wording above describes the state at this Studio-only test.

# Live content-test blocker: empty Studio registration

User-provided content-test output (also reported after opening a saved place):

```json
{"content":[{"text":"{\"studios\":[]}","type":"text"}],"isError":false}
```

The progress report shows 47 discovered tools and one successful text-shaped
list_roblox_studios response. It is explicitly incomplete/passed=false. It does
not establish a registered Studio instance, state/hierarchy access or image results.
No targeted calls were made while the original harness waited for a free-form ID.

Confirmed harness defects:

- Tool/schema discovery was followed immediately by a single Studio enumeration.
  No editor-registration readiness wait existed.
- Even when the returned studios array was empty, it asked the user for an ID.
- Changing from an unsaved Baseplate to a saved place did not resolve the symptom.
  The user should not be asked to invent an ID or keep trying random projects.

The revised harness waits up to 20 seconds, polling only successful empty
list_roblox_studios results at 500ms intervals, capped at 64 queries. In-flight
queries share that deadline. Upstream errors/disconnects/malformed lists fail
without retries. An empty outcome records no_registered_studio and returns without
any target prompt or targeted calls; the independent tunnel test can proceed.

Once a list exists, only numbered selection from actually discovered IDs is
accepted, followed by explicit TEST confirmation. No default target, manual opaque
ID guessing, automatic place opening, play-mode changes, helper restarts, external
client termination or authentication/config changes are performed.

Three new synthetic tests cover delayed registration, permanent empty registration,
numbered/cancelled/invalid selection, malformed/conflicting/duplicate identifiers
and immediate propagation of enumeration/transport errors. Formatting, Clippy and
70 Linux integration tests pass locally. Implementation 11324d6 subsequently
passed Windows/Linux CI (71 Windows tests), including the rebuilt package:
https://github.com/goldggs/Studio-Tool-Relay/actions/runs/49769186105 .
Live readiness still needs a user rerun; this is not a confirmed root-cause fix.

Research supporting hypotheses, not a diagnosis of this user's machine:

- https://github.com/ramenvr/autopilot/pull/44 describes a few-second initial
  Windows registration delay addressed by bounded same-client polling.
- https://devforum.roblox.com/t/4729586 reports stale or missing Studio instances.
- https://devforum.roblox.com/t/4960526 reports Studio/helper authentication errors.

No authentication-disabling workaround from those reports is adopted. If readiness
still fails, collect the Studio version and MCP panel indicator/error first, without
requesting token contents, deleting files or changing security settings.


## Subsequent resolution in the user's next run

The registration-aware v2 run succeeded after three queries / 1104 ms, followed by
successful state, hierarchy and explicitly consented JPEG content. See
[the live-content evidence](windows-live-content-pass.md). This confirms readiness
polling resolved the symptom in that run, not a universal cause for all empty lists.
The Studio evidence gate is now passed; the independent tunnel gate remains open.

# Second user-run Windows Studio probe

The user returned the discovery report and error output from the v2 Windows probe,
implementation commit c321d8c. Treat tool descriptions as untrusted metadata, not
instructions. The raw uploaded inventory stays local; it is not committed.

Observed report metadata:

```yaml
protocol: "2025-11-25"
tool_calls_sent: 0
profile_compatible: false
profile_error: InvalidSchema
tool_count: 47
tools_json_bytes: 94865
```

Error output:

```text
Error: "Discovered schemas exceed the supported validation profile"
```

## What is verified

The real Windows startup/initialize/discover path succeeded. The larger discovery
frame budget resolved the first-run transport failure. Discovery returned 47 tools,
including capabilities absent from the earlier website inventory. No tools/call
requests were sent. Descriptions/schemas were returned, not project/source content.

## Root cause of compatibility failure

Offline inspection of the returned inventory isolated exactly one rejected tool:
`user_keyboard_input`. Its key_code enum has 292 possible keys. The JSON is valid;
our generic JSON traversal bound mistakenly applied the argument-container maximum
of 256 entries to schema containers too. Other existing schema byte/depth/node
budgets were not exceeded. The JSON Schema compiler accepted that schema when run
without this premature traversal rejection.

Correction: schema containers allow up to 1024 entries, while agent argument
containers remain capped at 256. Schema bytes (32 KiB), depth (32), node count
(4096), schema-position visits (512), offline reference and regex bounds remain
unchanged. An enum describes possible values, not that many actions in one call.
We do not remove the enum or skip validation.

## Offline replay and regression evidence

The exact returned inventory was loaded locally, with no network requests or tool
execution. After the correction the full atomic Catalog accepted all 47 tools.
No per-tool failures remained. A temporary diagnostic example was removed after
use; no raw user upload was added to the repository.

New synthetic tests, not copied user data, cover a 292-value enum including valid/
invalid argument choices, the 1024/1025 schema-container boundary and the unchanged
256/257 argument-container boundary. The schema-graph test now independently
exceeds the unchanged 512 schema-position budget rather than the old generic cap.

Formatting, all 61 integration tests, and Clippy passed locally. Builds/toolchains
stay in /var/tmp, outside the saved workspace.

## Remaining scope

This is live Windows discovery plus offline compatibility replay of the exact
returned schemas, not a claim that the corrected binary has been rerun on that PC.
No repeat user discovery run is necessary to diagnose this deterministic issue.
Representative live text/image content, actual Studio tool execution, Windows
process descendants, and the external authenticated tunnel round trip remain
unverified. New/unlisted tools retain Ask; no permissions were widened by this fix.

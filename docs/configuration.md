# Configuration foundation

`config::Config` parses a versioned YAML file into validated immutable settings.
Start from config.example.yaml. It does not contain tokens, run commands, read
includes, or perform network/filesystem operations. The executable does not load
this configuration yet; wiring and safe persistence belong to the TUI/runtime.

| Field | Default | Accepted range |
| --- | --- | --- |
| schema_version | 1 | Exactly 1 |
| mcp_timeout_seconds | 30 | 1-600 |
| limits.records | 128 | 1-4096 |
| limits.call_bytes | 32768 | 1024-32768 |
| limits.result_bytes | 65536 | 1024-65536 |
| limits.total_result_bytes | 8388608 | At least result_bytes, at most 16 MiB |
| limits.queue_seconds | 30 | 1-300 |
| tools | Empty overrides | At most 256 exact valid tool IDs, values allow/ask/deny |

Missing fields use defaults; `{}` is valid. Unknown keys, duplicate keys, extra YAML
documents, invalid types/versions/ranges fail closed. No wildcard/prefix overrides.
Configuration input is at most 64 KiB, depth 16, 4096 nodes, 8192 parser events;
anchors/aliases are disabled. Includes/interpolation features are not compiled.
Do not echo parser snippets because future config may contain sensitive paths.

`policy()` builds the Balanced exact-name preset then applies explicit overrides.
Unknown names remain Ask; an override for a nonexistent tool does not make it exist.
Raw Policy::default() remains all-Ask. See permissions.md for the complete mapping.

`replace()` parses/validates a new document before replacing the previous Config.
A failed replacement leaves the old configuration intact. This is in-memory staging,
not an atomic disk-save implementation. `to_yaml()` serializes normalized settings;
it does not preserve original comments/formatting.

Limits apply when a Session is created. Replacing Config does not silently mutate
an active session. Live tool-policy editing must invoke the existing local policy
action, not reconstruct a session or revive expired/rejected requests. Persisting
that edit is a separate explicit UI operation in the upcoming TUI phase.

# Configuration and persistence

`config::Config` parses a versioned YAML file into validated immutable settings.
Start from config.example.yaml. It does not contain tokens, run commands, read
includes, or perform network/filesystem operations. The mock executable uses the
separate `settings` adapter to load/persist it. See [operation](mock-testing.md).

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
A failed replacement leaves the old configuration intact. This method only stages
in memory; `settings::Store` performs persistence. `to_yaml()` normalizes settings;
it does not preserve original comments/formatting.

Limits apply when a Session is created. Replacing Config does not silently mutate
an active session. Live tool-policy editing must invoke the existing local policy
action, not reconstruct a session or revive expired/rejected requests. Persisting
that edit is a separate explicit UI operation. The mock UI activates policy only
after successful save/reload and reports that other changes require a restart.

## Filesystem adapter

`settings::Store` reads at most 64 KiB plus one oversize-detection byte. Missing
files use defaults without writing. Invalid/unreadable startup configuration does
not enable a default-policy session. Invalid later reloads retain active policy.
A valid staged repair can explicitly replace a syntactically invalid file.

Save requires a prior load baseline. A same-directory create-new `.lock` sidecar
serializes cooperating writers. Compare the current file bytes with the baseline,
validate/serialize the full draft, write and sync a private same-directory tempfile,
compare again, close the staged handle, then use tempfile's atomic replace
primitive. Windows sharing/access errors get up to 20 retries at 25 ms on the
worker; every replacement retry rechecks the baseline. Persistent denial fails
closed and never deletes the original file. Only acknowledge and
activate after successful replacement. Conflicts/I/O failures retain active policy
and the draft. There is no remove-original-then-rename fallback. Tests include
concurrent readers and lock cleanup after conflict. Errors expose typed categories,
not YAML snippets, paths or OS diagnostic prose.

One bounded worker owns file I/O; the UI does not wait for disk. One operation is
in flight from the UI. A pending save freezes its editor until acknowledgement;
Esc can close it, but does not cancel an already-started disk operation. Quit warns
that it may already commit. Restart always reloads/validates actual disk state.

This is atomic visibility, not a power-loss-proof journal or hostile-filesystem
CAS. Directory flushing/Windows ACL preservation/hardening are not claimed.
File symlinks and non-regular files are refused; parent-directory symlink races,
local hostile writers and replacement between the final check and rename are not
an isolation boundary. Use a user-owned configuration directory. After a crash,
a stale `.lock` or staged tempfile may remain. Ensure no relay process is running,
then remove only that stale sidecar/tempfile and reload before saving. Never clear
a lock as a workaround while another instance is writing. No secrets belong in
this Phase 2 YAML. Comments/formatting are not retained by normalized saves.

# Balanced default permissions

Engineering defaults mapped to the official inventory checked 2026-12-15:
https://create.roblox.com/docs/studio/mcp.md

Live discovery is authoritative for availability/schemas. These tools have not been
executed against real Studio. Exact known names only; new/unknown names default to
Ask, while nonexistent names fail catalog validation before approval.

| Tool | Default | Reason |
| --- | --- | --- |
| `script_read` | Allow | Read source |
| `script_search` | Allow | Search script names |
| `script_grep` | Allow | Search source contents |
| `multi_edit` | Ask | Modify/create scripts |
| `generate_animation` | Ask | Generate assets/content |
| `generate_mesh` | Ask | Generate assets/content |
| `generate_material` | Ask | Generate assets/content |
| `generate_procedural_model` | Ask | Generate model/content |
| `generate_avatar` | Ask | Generate assets/content |
| `wait_job_finished` | Allow | Observe an already-started job |
| `search_asset` | Allow | Search catalog/inventory |
| `insert_asset` | Ask | Insert external content |
| `upload_image` | Ask | Fetch/upload content |
| `store_image` | Ask | Read local file, possible exfiltration |
| `subagent` | Ask | Autonomous multi-step delegation |
| `search_game_tree` | Allow | Explore hierarchy |
| `inspect_instance` | Allow | Read properties |
| `execute_luau` | Ask | Arbitrary code in any datamodel |
| `get_studio_state` | Allow | Read state |
| `start_stop_play` | Ask | Change play state |
| `get_console_output` | Allow | Read output |
| `screen_capture` | Ask | Current tool also supports video/expanded capture |
| `character_navigation` | Ask | Simulate actions |
| `user_keyboard_input` | Ask | Simulate input |
| `user_mouse_input` | Ask | Simulate input |
| `http_get` | Allow | Documented Roblox documentation-only fetch |
| `skill` | Allow | Read reference material |
| `list_place` | Allow | List available places |
| `open_place` | Ask | Change/open target content |
| `save_place` | Ask | Persist changes |
| `close_place` | Ask | Close content; possible target-ID change |
| `list_roblox_studios` | Allow | Enumerate Studio instances |
| `submit_feedback` | Ask | Outbound report |

This supersedes tentative screenshot auto-allow and bundled playtest grants in the
historical notebook. The user chose Balanced categories; these conservative
individual engineering defaults are editable through YAML and the separate mock
TUI settings. Production live-tool settings wiring remains Phase 3.
There are no default Deny entries; explicit Deny overrides are supported.

`Policy::balanced()` is central; `Config::policy()` layers exact YAML overrides.
Raw `Policy::default()` remains all-Ask for conservative library/test use. Tool
annotations never establish permission. No prefix/wildcard auto-allow rules.

Approving subagent approves a powerful delegation request. The relay cannot review
internal operations performed inside one approved upstream call. Approved Luau is
not sandboxed. Captures/video and external content can consume resources or expose
sensitive content even when they do not edit a script.

## Observed Windows inventory follow-up

The user's second probe discovered 47 tools, versus the earlier 33-tool website
baseline. Discovery is authoritative; no execution was attempted. Existing exact
preset entries stay unchanged. The website's `skill` name was not discovered;
there is no automatic rename or approval transfer to similarly named tools.
These 15 observed names absent from the earlier table all remain **Ask**:

- `open_cloud_invoke`
- `get_roblox_skill`
- `list_plugin_actions`
- `auto_setup_avatar`
- `list_plugin_guis`
- `capture_plugin_gui`
- `open_plugin`
- `create_skill`
- `generate_scene`
- `segment_mesh`
- `list_roblox_skills`
- `generate_texture`
- `get_best_practices`
- `video_capture`
- `edit_skill`

In particular, Open Cloud calls can have remote write/upload effects and plugin or
skill operations can carry broader behavior. Do not auto-allow new names based on
read-sounding labels or server annotations. An explicit settings decision, not a
schema-compatibility fix, is required to change these defaults.

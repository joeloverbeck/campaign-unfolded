# Why a Codex seat's profile is as it is

What was read in Codex's source, or measured on the real client, for the settings that keep a Codex seat to its own tools, its own conversation and its own folder. Each finding names the version it was read at. What a seat shows because of them is in [what each client does at a seat](../what-clients-do-at-a-seat.md#what-a-codex-seat-can-use-and-reach), and the profile itself in [`unfolded-client-launch`](https://github.com/joeloverbeck/unfolded-tabletop/blob/8a046fc1ce07e153c255f46fcc329cfd6993acfa/client-launch/src/profile.rs), which came from this table.

## Tools called directly, read at 0.177.3

The live isolation probe of 2026-12-12 ([#14](https://github.com/joeloverbeck/campaign-unfolded/issues/14)) found that the profile of that day left the Codex seat's model in code mode: one JavaScript `exec` tool with `view_image`, `apply_patch` and the MCP resource tools inside it, `wait`, `clock.sleep` and the async user-message tools beside it, and the client's own `codex_tui` thread tools; and a held `wait_for_event` polled by a model turn about every 10 s.

Read in openai/codex at rust-v0.177.3:

- `core/src/tools/mod.rs` (`requested_tool_mode`: the model catalog's `tool_mode` overrides the `code_mode` features, and `gpt-6.2-sol` ships `code_mode_only` in `models-manager/models.json`);
- `model-provider/src/provider.rs` (a configured `model_catalog_json` makes a static catalog that no refresh replaces, for the OpenAI provider too);
- `core/src/tools/spec_plan.rs` (`apply_patch` comes from the catalog's `apply_patch_tool_type`, `clock`, `request_user_input_async` and `send_message_to_user_async` from its `experimental_supported_tools`, tool search, which hides tool servers' tools behind it, from `supports_search_tool`; `view_image`, `sleep_tool`, `goals` and `shell_snapshot` are features; `request_user_input` is `[tools.experimental_request_user_input]`; the MCP resource tools come with any tool server);
- and `tui/src/dynamic_tools_mcp.rs`, `app_server_session.rs` and `dynamic_tools.rs` (the interactive client always adds its `codex_tui` thread tools: as a tool server of all thirteen, or, when a configured server already has that name, as six deferred ones, `list_threads`, `list_archived_threads`, `read_thread`, `wait_threads`, `set_thread_title` and `set_thread_archived`; no setting removes them).

`codex debug models --bundled` prints the catalog the program ships.

## Subagents, read at 0.177.3

The Codex re-probe of 2026-12-12 found 0.177.3 warning at startup that `[features].multi_agent` is deprecated. At rust-v0.177.3 its feature is `Stage::Deprecated`, and `codex-rs/config/src/loader/mod.rs` warns whenever the user's configuration sets it; `Config::multi_agent_version_override` in `codex-rs/core/src/config/mod.rs` disables subagent tools whenever `[agents] enabled` is false, whatever the model selects, unless `[features] multi_agent_v2` is on (off by default). The profile therefore sets `multi_agent_v2 = false` in its place and keeps `[agents] enabled = false`; the live check fails on any deprecation warning.

## Ancestor project roots and skills, read at 0.177.4

Ancestor project-root and skill discovery, read in `openai/codex` at `rust-v0.177.4`: `codex-rs/config/src/project_root_markers.rs` and `codex-rs/config/src/loader/mod.rs` (`discover_project_root`) walk ancestors above `cwd` looking for `[".git"]` by default, loading ancestor `.codex/config.toml` and triggering repository discovery if the owner's home or store sits under a Git directory; `codex-rs/ext/skills/src/host_roots.rs` (`find_project_root` and `repo_agents_skill_roots`) scans `.agents/skills` up to the discovered project root; and `codex-rs/config/src/skills_config.rs` (`SkillsConfig`) and `codex-rs/config/src/config_toml.rs` default `[skills] include_instructions` and `[skills.bundled] enabled` to true.

The base configuration therefore sets `project_root_markers = []`, `[skills] include_instructions = false`, and `[skills.bundled] enabled = false`.

`table/tests/codex_live.rs` verifies this against the pinned Codex with an ancestor `.git/HEAD`, `.codex/config.toml`, and `.agents/skills/owner-bait/SKILL.md` planted in the stand-in owner's home.

At 0.179.0, `[skills] include_instructions = false` also keeps the tools `skills.list` and `skills.read` away: with a skill in its home and `host_skills_read` on, Codex offered both without that setting and neither with it, on 2026-12-21.

## Folder trust on startup, read at 0.177.4

Folder trust on startup, read in `openai/codex` at `rust-v0.177.4`: even with `project_root_markers = []`, `codex-rs/tui/src/config_update.rs` (`read_remote_project_trust`) still checks `default_project_root_markers()` (`[".git"]`) when deciding whether `cwd` is projectless, and blocks startup on the interactive folder trust prompt whenever an ancestor holds `.git/HEAD` unless `cwd` has `[projects.<folder>] trust_level = "trusted"`.

`codex-rs/config/src/loader/mod.rs` (`normalized_project_trust_keys` / `project_trust_key`) looks up the canonicalized path first (and solely, once `cwd` is canonicalized on Linux), so each seat's profile marks its canonicalized table-created folder trusted, matching Claude Code's `hasTrustDialogAccepted`.

That does not widen permissions or load ancestor configuration: `sandbox_mode = "read-only"` (`config_toml.rs` `derive_permission_profile`) and `approval_policy = "never"` (`core/src/config/mod.rs`) remain explicit, and `project_root_markers = []` keeps project-layer discovery scoped to the seat's own folder alone (which has no `.codex`).

## No background server, read and measured at 0.179.0

A client started with `--profile`, as every seat is, fresh or resumed, neither starts nor joins Codex's background server (`tui/src/daemon_startup.rs`, `exclusion`). On 2026-12-21 a seat's client was one process that left none behind after Ctrl-C twice. The same settings without `--profile` started an `app-server --managed-daemon` and its updater from the seat's home, which outlived the client and served its resume.

No repeatable check shows this. Every session of the live check passes `-c` to reach its stand-in model, and such an override keeps a client off the server by itself (`config_exclusion`).

## The owner's Codex Cloud tasks, measured at 0.179.0

`tui_multi_backend` is on by default since `32734e51a9`: a client signed in with ChatGPT adds the account's Codex Cloud tasks to the list that `/agents` opens, where whoever sits at the window could open one. The model's thread tools stay on the local conversations (`tui/src/app/app_server_events.rs`). On 2026-12-21 Codex 0.179.0 asked `codex-cloud-backend.chatgpt.com` once the list was open, so the profile sets `tui_multi_backend = false`.

## Calls that Codex makes by itself, read and measured at 0.179.0

- *The title.* The first prompt of a conversation that has no name is sent for a title (`tui/src/app/thread_routing.rs`, `handle_active_thread_event`), and no setting stops it. It goes to `gpt-5.6-luna` only where the client's catalog lists that model (`tui/src/app/thread_title.rs`). A seat's catalog lists the seat's model alone.
- *The recap* (`tui/src/app/recap.rs`), which `[tui] auto_recap = false` stops. When it comes, and what showed it, is in [A recap while you are away](../what-clients-do-at-a-seat.md#a-recap-while-you-are-away). A client takes its terminal to have focus until told otherwise (`tui/src/tui.rs`).

## What 0.180.0 turned on, read at 0.180.0

Two features are on by default since 0.180.0, read in `codex-rs/features/src/lib.rs`, and neither needs a setting in a seat's profile:

- `statsig_gates` asks OpenAI's service, as the client starts, which switches are on for the account. The whole of `codex-rs` reads one, `codex_linux_pin_sandbox_helpers` (`sandboxing/src/linux.rs`), for the helper programs of the shell's sandbox, which a seat never starts. No switch changes a seat's tools, model or calls.
- `incremental_exec_tools` works in code mode alone (`core/src/tools/spec_plan.rs`), which the seats' catalog turns off.

The files that decide [the background server](#no-background-server-read-and-measured-at-01790) (`daemon_startup.rs`), [the title and the recap](#calls-that-codex-makes-by-itself-read-and-measured-at-01790) (`thread_title.rs`, `recap.rs`), the tools (`spec_plan.rs`) and the model catalog (`models.json`) are the same at both versions.

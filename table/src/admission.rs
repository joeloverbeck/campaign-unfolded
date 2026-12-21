//! Admission: whether a subscription client may play a seat, and the role-bound session
//! it is launched as.
//!
//! **Where each client runs.** Each client plays seats from a home of its own in the
//! table's private data folder, never the owner's: Claude Code's configuration directory
//! (`CLAUDE_CONFIG_DIR`) and Codex's home (`CODEX_HOME`). So no session reads the owner's
//! instructions, memories, hooks, plugins or tool servers, and the home holds its own
//! subscription sign-in, which the owner makes once. Each seat's session gets a folder of
//! its own for its controller epoch, and a profile whose only tool server is that seat's
//! bridge. That folder is also the session's `HOME`, with its XDG folders inside, so
//! neither the client nor anything it runs reads the owner's shell startup files, Git or
//! GitHub sign-ins, or other configuration; the launcher's own checks of a client run
//! from a home beside the client's, such as `clients/claude-home`.
//!
//! **What reaches the model.** Measured on 2026-12-12 with Claude Code 2.1.346 against a
//! fake model server (`tests/pinned_claude.rs`): a prompt given at launch is sent before
//! the seat's tool server connects, so that turn offers the model no tools, and neither
//! `MCP_CONNECTION_NONBLOCKING=0`, `alwaysLoad`, `CLAUDE_CODE_MCP_STARTUP_WAIT_MS` nor
//! naming the server's tools makes it wait. So a Claude Code session opens with no prompt
//! and the owner types it. Every later turn offers the seat's tools, with a placeholder of
//! the client's own unless tool search is off. `--tools ""`, `--permission-mode dontAsk`
//! with the `mcp__campaign-seat` rule, `--strict-mcp-config` and
//! `--disable-slash-commands` remove none of the seat's tools. What the subscription route
//! adds, `EndConversation`, the `advisor` and the account's email address, and why each
//! session has a runtime folder of its own, are in `docs/what-clients-do-at-a-seat.md`.
//! That text stood in the README until 2026-12-21, so the records below that name the
//! README mean that page.
//!
//! **What is checked before play.** That the client is installed; that its sign-in, as the
//! session would see it, is the owner's subscription and nothing billed by use; that no
//! machine-wide setting the session cannot escape routes it elsewhere; and that the owner
//! has confirmed the account allows no charges past the plan. Neither client shows that
//! last setting to a local command, so the owner's confirmation, tied to the client's
//! version, is what the table can hold. A route the table cannot check is refused. And
//! that the client passed `scripts/check-clients`, its opt-in checks against a stand-in
//! model, with the installed version and the launch profile the table now gives its seats,
//! named by the profile's fingerprint.
//!
//! **The only route.** A client's session reaches its seat only through the launcher,
//! which runs these checks first. The launcher records each session it admits and gives
//! that session's seat server, through the profile, the admission it checks before it
//! serves; it serves no other session. A seat handed over without a client is played by
//! a stand-in the owner drives by hand, and its seat server serves no client's session.
//!
//! **What the session inherits.** Only an allowlist of the owner's environment, so no
//! API key, token, gateway or provider switch reaches it. What was left out is named in
//! the readiness result, for the owner alone.
//!
//! Sources, read for Claude Code 2.1.346 and codex-cli 0.177.0: code.claude.com
//! (authentication, settings, CLI reference, environment variables, MCP) and the
//! openai/codex source (login status, config layering, `forced_login_method`, MCP server
//! configuration, global `AGENTS.md`). Measured client facts shared across the Unfolded
//! ecosystem are gathered in https://github.com/joeloverbeck/unfolded-tabletop/issues/172.
//!
//! The seats' model and effort, read on 2026-12-12 for Claude Code 2.1.346 and
//! codex-cli 0.177.3. Claude Code: `claude --help` (`--model` takes an alias such as
//! `opus` or a full name; `--effort` takes low, medium, high, xhigh or max, for the
//! session) and code.claude.com/docs/en/model-config (the `opus` alias; effort is taken
//! first from `CLAUDE_CODE_EFFORT_LEVEL`, which no session inherits, then a level picked
//! in the session, then `--effort`, then settings, and Opus defaults to medium). Codex:
//! `codex --help` and `codex resume --help` (`--profile` layers
//! `$CODEX_HOME/<name>.config.toml` on the home's own configuration; no flag sets effort,
//! and `-c` is deprecated in favour of configuration), learn.chatgpt.com/docs/config-file/
//! config-reference (`model`; `model_reasoning_effort`, one of the levels the model
//! advertises) and openai/codex at rust-v0.177.3 (`ConfigToml.model` and
//! `.model_reasoning_effort`; models.json lists `gpt-6.2-sol` with `high` among its
//! levels and `low` as its default).
//!
//! The Claude Code pin moved from 2.1.346 to 2.1.347 on 2026-12-15. Checked: `claude
//! --help` prints the same text at both versions; each environment variable, settings
//! key and feature flag the profile sets or the README names occurs in the 2.1.347
//! program as often as in 2.1.346's, and around the profile's environment variables the
//! program's text differs only in the names stored next to them; Claude Code's changelog
//! entry for 2.1.347 changes none of them. Its one breaking change near the profile, that
//! `~/.claude` instructions stop loading once `CLAUDE_CONFIG_DIR` is set, leaves the
//! seats with none, as `CLAUDE_CODE_DISABLE_CLAUDE_MDS` already did. The documentation's
//! environment-variable, settings, sessions, CLI and MCP pages, read the same day and not
//! versioned, describe each as before. The check against a fake model server
//! (`tests/pinned_claude.rs`) then found 2.1.347 listing each folder above the seat's,
//! the owner's home among them, and the profile names its files from the seat's folder
//! since: see `MCP_CONFIG_FILE`.
//!
//! The Claude Code pin moved from 2.1.347 to 2.1.348 on 2026-12-15, with no live run
//! between. Checked with `scripts/compare-claude-versions 2.1.347 2.1.348`: `claude --help`
//! differs only in the wording of `--allow-account-switch`, which the profile does not
//! use, and no name the table relies on is gone from 2.1.348. Ten of those names are on a
//! different number of the lines that `strings -n 6` prints from the program, which is
//! what the script counts: `--resume`, `CLAUDE_CODE_OAUTH_TOKEN`, `CLAUDE_CONFIG_DIR`,
//! `HTTP_PROXY`, `XDG_CONFIG_HOME`, `apiKeyHelper`, `enabledPlugins`, `forceLoginMethod`,
//! `forceLoginOrgUUID` and `mcpServers`. For each, the 60 characters on either side of
//! every place it occurs in those lines were compared between the two releases. Where they
//! differ, either other strings are stored next to the name, or 2.1.348 has the name in
//! one place more. `HTTP_PROXY`, `enabledPlugins`, `forceLoginMethod` and `mcpServers`
//! occur as often in both, so only the strings next to them changed. Each of the other six
//! is in one place more: a new message for `CLAUDE_CODE_OAUTH_TOKEN` (a revoked token),
//! `CLAUDE_CONFIG_DIR` (`~/.claude` instructions no longer loading), `XDG_CONFIG_HOME`
//! (`gh`'s settings folder in a cloud session) and `forceLoginOrgUUID` (a sign-in to an
//! organization the settings do not allow); `apiKeyHelper` stored after `Bearer`; and
//! `--resume` on a line of its own, among the program's machine code.
//!
//! Of the environment variables the script lists as new or gone, two are names found in
//! both releases, cut one letter late, into the string stored after them:
//! `CLAUDE_CODE_REMOTE_TOOLS_SERVEM` is `CLAUDE_CODE_REMOTE_TOOLS_SERVE`, and
//! `CLAUDE_CODE_MEMORY_API_TOKENA` is `CLAUDE_CODE_MEMORY_API_TOKEN`. The other gone ones,
//! the four `CLAUDE_HOOK_GATE_` names and Python's `ENABLE_USER_SITE`, belong to a Python
//! hook gate that 2.1.347 embeds and 2.1.348 does not. The profile sets
//! none of the new or gone variables, and a session inherits only `INHERITED`.
//!
//! Claude Code's changelog entry for 2.1.348, read at
//! https://github.com/anthropics/claude-code/blob/074abf576a58922e3430bad3def0553dec5e4ae6/CHANGELOG.md,
//! changes nothing the profile's flags, settings or environment variables do for a seat.
//! Its change to resuming on another account names VS Code and `claude -p`, where a Claude
//! plan's chat would go on with a Console API key; a seat resumes interactively, with
//! `--continue`, on the one sign-in. Its new `CLAUDE_CODE_RESTORE_CONFIG_FROM_BACKUP` acts
//! in `claude -p`. Its change to `dontAsk` mode is for a program that a permission rule
//! allows, run through `xargs`, and a seat has no Bash tool. The documentation, read the
//! same day and not versioned, at https://code.claude.com/docs/en/env-vars,
//! https://code.claude.com/docs/en/settings,
//! https://code.claude.com/docs/en/settings-reference,
//! https://code.claude.com/docs/en/sessions, https://code.claude.com/docs/en/cli-reference,
//! https://code.claude.com/docs/en/mcp and https://code.claude.com/docs/en/authentication,
//! names none of the variables new in 2.1.348, `CLAUDE_CODE_RESTORE_CONFIG_FROM_BACKUP`
//! among them. It describes each of the profile's flags and settings, its tool server's
//! entry and each Claude Code variable the profile sets as the profile uses them, but for
//! `ANTHROPIC_CONFIG_DIR`, which none of those pages names.
//!
//! The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.348 as
//! `scripts/check-clients claude --no-record` on 2026-12-15, passed, its full-paths
//! control again listing folders of the owner's home. The next live run confirms the
//! subscription route.
//!
//! The Claude Code pin moved from 2.1.348 to 2.1.349 on 2026-12-16, with no live run
//! between. Checked with `scripts/compare-claude-versions 2.1.348 2.1.349`: `claude --help`
//! is the same text, and no name the table relies on is gone from 2.1.349. Eight of those
//! names are on a different number of the lines that `strings -n 6` prints from the
//! program, which is what the script counts: `--resume`, `ANTHROPIC_API_KEY`,
//! `ANTHROPIC_BASE_URL`, `HTTP_PROXY`, `crossSessionInbound`, `enabledPlugins`,
//! `mcpServers` and `subscriptionType`. For each, the 60 characters on either side of
//! every place it occurs in those lines were compared between the two releases. Four
//! occur as often in both, with other strings stored next to them: `ANTHROPIC_API_KEY`,
//! `HTTP_PROXY`, `enabledPlugins` and `subscriptionType`. `--resume` occurs as often too,
//! with one new message beside it, on `claude agents --json`. `mcpServers` is in one place
//! more, a message about invalid entries in an MCP configuration. `ANTHROPIC_BASE_URL` is
//! in four places more: three messages that say to set it on a runner rather than in a
//! repository's settings, and one pattern that matches the name. A seat never inherits
//! that variable. `crossSessionInbound` is in three places more, all messages that name a
//! message from a session of another config directory as refused or not delivered.
//!
//! Of the environment variables the script lists as new or gone, the one gone,
//! `CLAUDE_CODE_REMOTE_TOOLS_SERVEM`, is again `CLAUDE_CODE_REMOTE_TOOLS_SERVE` cut one
//! letter late, and both releases have that name. The profile sets none of the twelve new
//! ones, and a session inherits only `INHERITED`.
//!
//! Claude Code's changelog, read at
//! https://github.com/anthropics/claude-code/blob/6db6a63d593b8ec418e01b68639f16b63ca2f21c/CHANGELOG.md,
//! has no entry for 2.1.349 yet: its newest is 2.1.348. So what changed in 2.1.349 is
//! known here only from the program's strings, which show that a name exists, not what it
//! does. The documentation, read the same day and not versioned, at
//! https://code.claude.com/docs/en/env-vars, https://code.claude.com/docs/en/settings,
//! https://code.claude.com/docs/en/settings-reference,
//! https://code.claude.com/docs/en/sessions, https://code.claude.com/docs/en/cli-reference,
//! https://code.claude.com/docs/en/mcp and https://code.claude.com/docs/en/authentication,
//! names none of the variables new in 2.1.349. It still names each of the profile's flags
//! and settings, its tool server's entry and each Claude Code variable the profile sets,
//! but for `ANTHROPIC_CONFIG_DIR`, which none of those pages names. Its settings reference
//! says `crossSessionInbound: "refuse"` drops a message from another Claude Code session.
//!
//! The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.349 as
//! `scripts/check-clients claude --no-record` on 2026-12-16, passed, its full-paths
//! control again listing folders of the owner's home. The next live run confirms the
//! subscription route.
//!
//! The Claude Code pin moved from 2.1.349 to 2.1.351 on 2026-12-17, with no live run
//! between; 2.1.350 was never pinned. Checked with `scripts/compare-claude-versions
//! 2.1.349 2.1.351`: `claude --help` is the same text, no name the table relies on is
//! gone from 2.1.351, and no environment variable is new or gone. Two of those names are
//! on a different number of the lines that `strings -n 6` prints from the program:
//! `--resume` (88 to 89) and `firstParty` (22 to 23). Each occurs as often in both
//! releases, 111 and 24 times: only the strings stored next to them are split into lines
//! differently. Claude Code's changelog, read at
//! https://github.com/anthropics/claude-code/blob/6ddcb4a94cd8e65f335fa2f595f687e28b5d2922/CHANGELOG.md,
//! says only "Bug fixes and reliability improvements" for both 2.1.350 and 2.1.351. The
//! documentation, read the same day and not versioned, at the same seven pages as the move
//! before, names each Claude Code name the table relies on but these: Codex's `--last`; the
//! fields of `claude auth status` the readiness check reads, `loggedIn`, `apiProvider`,
//! `firstParty` and `subscriptionType`; `hasCompletedOnboarding`, which the table writes
//! into the seats' configuration; and the two feature flags the README names. It now names
//! `ANTHROPIC_CONFIG_DIR`, which earlier moves found on none of those pages: its
//! environment-variable page says the variable overrides the folder that holds the
//! Anthropic profiles the authentication page describes. That fits the profile's use of it.
//! The profile points it at the seat's own empty `profiles` folder, so that no Anthropic
//! profile can take over a lapsed sign-in's billing. The owner's own value is in `ROUTES`,
//! never inherited. The words "No conversation found to continue" are in both releases'
//! programs, once each.
//!
//! The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.351 as
//! `scripts/check-clients claude --no-record` on 2026-12-17, passed, its full-paths
//! control again listing folders of the owner's home. The next live run confirms the
//! subscription route.
//!
//! The Claude Code pin moved from 2.1.351 to 2.1.353 on 2026-12-21, with no live run
//! between; 2.1.352 was never pinned. Checked with `scripts/compare-claude-versions
//! 2.1.351 2.1.353`: `claude --help` differs only in the wording of `--strict-mcp-config`,
//! which now says that the client's built-in MCP servers stay beside those of
//! `--mcp-config`, and no name the table relies on is gone from 2.1.353. Twenty of those
//! names are on a different number of the lines that `strings -n 6` prints from the
//! program, or occur a different number of times in them. The text around each was
//! compared:
//! - `--mcp-config` (41) and `subscriptionType` (3) occur as often in both. Beside the
//!   first is the new wording of `--strict-mcp-config`.
//! - `--profile` (25 to 22), `ANTHROPIC_API_KEY` (52 to 51), `ANTHROPIC_AUTH_TOKEN` (21 to
//!   20) and `AWS_BEARER_TOKEN_BEDROCK` (4 to 3) lost sentences of advice on `ant auth
//!   login`, on an exported key and on Terraform.
//! - `--continue` (28 to 29), `--resume` (111 to 113), `--permission-mode` (14 to 15),
//!   `--version` (30 to 31), `CLAUDE_CODE_OAUTH_TOKEN` (37 to 38), `mcpServers` (59 to 60),
//!   `extraKnownMarketplaces` (33 to 34) and `enabledPlugins` (38 to 48) are in new
//!   messages and descriptions: on `claude -p` results, a worktree's session, another
//!   sign-in, workspace trust, Node's proxy, a sign-in without access, a runner's servers
//!   and the managed setting `pluginRedirects`.
//! - `CLAUDE_CONFIG_DIR` (32 to 36) is in new messages: that it needs a full path, which
//!   the table gives it, on a runner's folder, and on the advisor's setting.
//! - `HTTPS_PROXY` (54 to 61) and `HTTP_PROXY` (24 to 26) are in new advice and a new script
//!   for programs run in the client's sandbox. `DBUS_SESSION_BUS_ADDRESS` (1 to 3) and
//!   `XDG_RUNTIME_DIR` (7 to 8) are in new lists of variable names, and `LC_CTYPE` (3 to 5)
//!   in the script that records a shell's settings for the Bash tool, which no seat has.
//!
//! The profile sets none of the new or gone environment variables the script lists, and a
//! session inherits only `INHERITED`. One listed as new,
//! `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFICT`, is a name both releases have, cut a letter
//! late. The script left out one new name and one gone one, since it takes two names that
//! differ only in the last three letters of the shorter for one name cut in two places:
//! `CLAUDE_CODE_ENABLE_XAA` is gone, as the changelog says, and
//! `CLAUDE_CODE_ENABLE_DEPRECATED_ADVISOR` is new. The environment-variable page says the
//! second keeps the advisor tool after it turns off, which the advisor's page dates to
//! January 2027. No session inherits it, and the page still says that
//! `CLAUDE_CODE_DISABLE_ADVISOR_TOOL`, which the profile sets, turns the tool off.
//!
//! Claude Code's changelog, read at
//! https://github.com/anthropics/claude-code/blob/1f121d9cf2ba4c044b5376c8e062e8bc9fa6ac74/CHANGELOG.md,
//! has long entries for 2.1.352 and 2.1.353. None asks for a change to the profile. These
//! come near a seat:
//! - Skills from MCP servers are generally available. The seat's server offers tools alone,
//!   and `--disable-slash-commands` turns every skill off.
//! - With `--tools ""`, Claude no longer writes made-up tool calls when it has no tools. The
//!   check's seat, which has its server's tools, got the same system prompt as on 2.1.351.
//! - A conversation resumed with `CLAUDE_CODE_DISABLE_AUTO_MEMORY` set no longer saves
//!   memories, and two ways to lose the sign-in while it is being renewed are fixed.
//! - Desktop notifications show the start of Claude's reply on most claude.ai accounts. The
//!   terminal page says none leaves tmux unless `allow-passthrough` is on, and the table's
//!   own tmux server reads no configuration that turns it on. A seat started by hand in
//!   Ghostty or Kitty may show one: `showNotificationPreviews`, which the profile does not
//!   set, turns the preview off.
//! - Some model requests of a subscription with certificate settings of its own go to paths
//!   under `/v1/messages/`, and from January 2027 so will some behind a proxy. No session
//!   inherits either, and the fake model server answers those paths.
//!
//! The documentation, read the same day and not versioned, at the same seven pages, leaves
//! out the same names as at the move before, so none is newly documented. Its MCP page
//! names built-in servers, such as `computer-use`, that `--strict-mcp-config` may now leave
//! in. The check's seat was offered none of their tools; only a live run shows what the
//! subscription route offers. The words "No conversation found to continue" are in both
//! releases' programs, once each.
//!
//! The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.353 as
//! `scripts/check-clients claude --no-record` on 2026-12-21, passed, its full-paths
//! control again listing folders of the owner's home. Its requests were set beside those
//! kept from 2.1.351's check of 2026-12-17. Apart from its version, the client changed two
//! things: the one-token `quota` request before the first turn names Haiku 4.5 in place of
//! the seat's model, and `EndConversation` is described as for a user who asks to end the
//! conversation permanently. The next live run confirms the subscription route.
//!
//! Beside a seat's turns, Claude Code 2.1.353 made two calls to a model in that check, read
//! on 2026-12-21 (#152). The requests kept from 2.1.351's check hold both too:
//! - *The title*: a request for a name for the session, from the first line typed. It offers
//!   no tools, its system prompt opens "You are naming a coding session", and it asks for one
//!   field, `title`. Against the fake model server it went to the seat's own model,
//!   `claude-opus-5-5`, at medium effort, twice in a session of one turn. Nobody has seen the
//!   request on the subscription. What is known there: the sessions page says it goes to "the
//!   small/fast model, normally a Haiku-class model"; and #152 records that the client's own
//!   totals name Haiku 5.5 in all 35 conversations kept until that day, from 2.1.346 on. In
//!   the two of the live run of 2026-12-21 (#117), the amount was the same, with 16 tokens of
//!   output. Its effort there is not known.
//! - *The quota request*: one token, before the first turn, which 2.1.353 sends to
//!   `claude-haiku-4-5-20251001` with no effort. The live totals name no Haiku 4.5.
//!
//! The profile turns the title off with `CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1`. The
//! environment-variable page, read the same day, says that it stops updates of the
//! terminal's title, "also skips the background small/fast-model request that generates a
//! session title", and turns off status reports to the terminal; the sessions page says that
//! a terminal session then gets no title. The table reads neither the terminal's title nor
//! its status, and a seat resumes with `--continue`, not by a title. With the variable, the
//! check saw no such request, and both turns of the seat's session were those of its control
//! without the variable, but for the session's identifier. The check fails on any request to
//! the model but a turn and the quota request; its control must ask for a title. The next
//! live run shows whether Haiku leaves the client's totals.
//!
//! The Codex pin moved from 0.177.0 to 0.177.3 on 2026-12-12, before a live run. Checked:
//! `codex --help`, `codex resume --help` and `codex login --help` at 0.177.3 still offer
//! `--version`, `--profile`, `-C/--cd`, `resume --last` and `login status`, as the
//! table uses them; at rust-v0.177.3 the source still reads every key the profile
//! writes, with the same values (`forced_login_method`, `model_provider`,
//! `approval_policy`, `sandbox_mode`, `web_search`, `project_doc_max_bytes`,
//! `developer_instructions`, `model`, `model_reasoning_effort`, the `[features]` keys
//! `shell_tool`, `unified_exec`, `apps`, `plugins`, `image_generation` and `multi_agent`,
//! `[agents] enabled`, and each tool server's `command`, `args`, `env`, `required`,
//! `startup_timeout_sec`, `tool_timeout_sec`, `default_tools_approval_mode` and
//! `enabled_tools`); and rust-v0.177.0...rust-v0.177.3 changes no CLI, configuration,
//! feature, tool or MCP source, only the model catalog (GPT-6.3 Astra added;
//! `gpt-6.2-sol` keeps its levels), streaming, context estimates, audio and release
//! builds. The first live run confirms it.
//!
//! The live isolation probe of 2026-12-12 (#14) found that profile left the Codex seat's
//! model in code mode: one JavaScript `exec` tool with `view_image`, `apply_patch` and the
//! MCP resource tools inside it, `wait`, `clock.sleep` and the async user-message tools
//! beside it, and the client's own `codex_tui` thread tools; and a held `wait_for_event`
//! polled by a model turn about every 10 s. Read in openai/codex at rust-v0.177.3:
//! `core/src/tools/mod.rs` (`requested_tool_mode`: the model catalog's `tool_mode`
//! overrides the `code_mode` features, and `gpt-6.2-sol` ships `code_mode_only` in
//! `models-manager/models.json`); `model-provider/src/provider.rs` (a configured
//! `model_catalog_json` makes a static catalog that no refresh replaces, for the OpenAI
//! provider too); `core/src/tools/spec_plan.rs` (`apply_patch` comes from the catalog's
//! `apply_patch_tool_type`, `clock`, `request_user_input_async` and
//! `send_message_to_user_async` from its `experimental_supported_tools`, tool search, which
//! hides tool servers' tools behind it, from `supports_search_tool`; `view_image`,
//! `sleep_tool`, `goals` and `shell_snapshot` are features; `request_user_input` is
//! `[tools.experimental_request_user_input]`; the MCP resource tools come with any tool
//! server); and `tui/src/dynamic_tools_mcp.rs`, `app_server_session.rs` and
//! `dynamic_tools.rs` (the interactive client always adds its `codex_tui` thread tools:
//! as a tool server of all thirteen, or, when a configured server already has that name,
//! as six deferred ones, `list_threads`, `list_archived_threads`, `read_thread`,
//! `wait_threads`, `set_thread_title` and `set_thread_archived`; no setting removes
//! them). `codex debug models --bundled` prints the catalog the program ships. The opt-in
//! check `table/tests/codex_live.rs` runs the pinned Codex with this profile against a
//! stand-in model and records what each request offers.
//!
//! The Codex re-probe of 2026-12-12 found 0.177.3 warning at startup that
//! `[features].multi_agent` is deprecated. At rust-v0.177.3 its feature is
//! `Stage::Deprecated`, and `codex-rs/config/src/loader/mod.rs` warns whenever the user's
//! configuration sets it; `Config::multi_agent_version_override` in
//! `codex-rs/core/src/config/mod.rs` disables subagent tools whenever `[agents] enabled` is
//! false, whatever the model selects, unless `[features] multi_agent_v2` is on (off by
//! default). The profile therefore sets `multi_agent_v2 = false` in its place and keeps
//! `[agents] enabled = false`; the live check fails on any deprecation warning.
//!
//! The Codex pin moved from 0.177.3 to 0.177.4 on 2026-12-13. Checked:
//! `openai/codex` `rust-v0.177.3...rust-v0.177.4` has two commits (`3700437`
//! composer-prediction access-program fix and `50c90d2` version bump), with zero CLI,
//! configuration, feature, tool, model-catalog or MCP changes; `codex --help`,
//! `codex resume --help`, `codex login --help` and `codex debug models --bundled` on the
//! installed 0.177.4 match 0.177.3; and `scripts/check-clients codex` passes against
//! 0.177.4. The next live run confirms the subscription route.
//!
//! Ancestor project-root and skill discovery, read in `openai/codex` at `rust-v0.177.4`:
//! `codex-rs/config/src/project_root_markers.rs` and
//! `codex-rs/config/src/loader/mod.rs` (`discover_project_root`) walk ancestors above
//! `cwd` looking for `[".git"]` by default, loading ancestor `.codex/config.toml` and
//! triggering repository discovery if the owner's home or store sits under a Git
//! directory; `codex-rs/ext/skills/src/host_roots.rs` (`find_project_root` and
//! `repo_agents_skill_roots`) scans `.agents/skills` up to the discovered project root;
//! and `codex-rs/config/src/skills_config.rs` (`SkillsConfig`) and
//! `codex-rs/config/src/config_toml.rs` default `[skills] include_instructions` and
//! `[skills.bundled] enabled` to true. The base configuration therefore sets
//! `project_root_markers = []`, `[skills] include_instructions = false`, and
//! `[skills.bundled] enabled = false`. `table/tests/codex_live.rs` verifies this against
//! the pinned Codex with an ancestor `.git/HEAD`, `.codex/config.toml`, and
//! `.agents/skills/owner-bait/SKILL.md` planted in the stand-in owner's home, together
//! with a built-in negative control that strips those three settings and confirms Codex
//! opens ancestor `.codex/config.toml`, scans `.agents/skills`, and injects
//! `<skills_instructions>` naming `owner-bait` into model requests.
//!
//! Folder trust on startup, read in `openai/codex` at `rust-v0.177.4`: even with
//! `project_root_markers = []`, `codex-rs/tui/src/config_update.rs`
//! (`read_remote_project_trust`) still checks `default_project_root_markers()` (`[".git"]`)
//! when deciding whether `cwd` is projectless, and blocks startup on the interactive folder
//! trust prompt whenever an ancestor holds `.git/HEAD` unless `cwd` has
//! `[projects.<folder>] trust_level = "trusted"`. `codex-rs/config/src/loader/mod.rs`
//! (`normalized_project_trust_keys` / `project_trust_key`) looks up the canonicalized path
//! first (and solely, once `cwd` is canonicalized on Linux), so each seat's profile marks
//! its canonicalized table-created folder trusted, matching Claude Code's
//! `hasTrustDialogAccepted`. That does not widen permissions or load ancestor
//! configuration: `sandbox_mode = "read-only"` (`config_toml.rs`
//! `derive_permission_profile`) and `approval_policy = "never"` (`core/src/config/mod.rs`)
//! remain explicit, and `project_root_markers = []` keeps project-layer discovery scoped
//! to the seat's own folder alone (which has no `.codex`).
//!
//! The Codex pin moved from 0.177.4 to 0.179.0 on 2026-12-21 (#145).
//! `rust-v0.177.4...rust-v0.179.0` (`50c90d2e92...def35dcf1e`) has 390 commits. The installed
//! releases, compared directly, print the same `codex --help`, `codex resume --help`,
//! `codex login --help` and `codex debug models --bundled`, byte for byte. Their sources at
//! both tags, and the two releases run with a seat's own profile and no `-c` override
//! against a stand-in of every host they asked, give each group of changes this effect on a
//! seat:
//!
//! - *The background server* (`5c28256138`, `2dd6f1db54`, `d6c8ee3f93`): none.
//!   `tui/src/daemon_startup.rs` (`exclusion`) keeps a client started with `--profile`, as
//!   every seat is, fresh or resumed, from starting or joining one, at both tags; the first
//!   two commits act only on a client that joined one, the third only in `codex update`. Run
//!   so, each release was one process that left none behind after Ctrl-C twice. The control,
//!   0.179.0 with the same settings but no `--profile`, started an
//!   `app-server --managed-daemon` and its updater from the seat's home, which outlived the
//!   client and served its resume. No repeatable check guards this: every session of the live
//!   check passes `-c` to reach its stand-in model, and such an override keeps a client off
//!   the server by itself (`config_exclusion`). So it rests on the source and that one
//!   measurement.
//! - *Memories and skills*: none. Importing another agent's memories (`f78fa6077c`, now on)
//!   starts only when someone types `/import`, and looks under `HOME`, the seat's own folder.
//!   `skills.list` and `skills.read` (`78b91c3706`, `02ba0a4ee4`, `bb50a756cc`) are offered
//!   with cloud skills, selected skill roots or an executor's own discovery of skills, none of
//!   which a seat has. Since `fb4cfc8f37` they are also offered for any enabled host skill
//!   while `host_skills_read` or `pathless_host_skills` is on, both off by default
//!   (`ext/skills/src/preparation.rs`, `core/src/session/mod.rs`). In a seat,
//!   `[skills] include_instructions = false` empties the catalog of host skills, which shuts
//!   that gate whatever those two say: with a skill in its home and `host_skills_read` on,
//!   0.179.0 offered both tools without that setting and neither with it, on 2026-12-21. At
//!   both releases a seat was offered the stand-in server's one tool and the three MCP
//!   resource tools alone, and the live check fails on any tool beyond a seat's own and those
//!   three.
//! - *Resuming and permissions*: none. `resume --last` continues the newest conversation of
//!   the home and starts a fresh one where there is none (`tui/src/lib.rs`); `0d05c71b67`
//!   changes the picker inside the client alone. The server now settles a new thread's
//!   permissions (`06a7dda18f`, `0f1e5ff669`), from the same configuration; a resumed
//!   thread's are its saved ones or the configuration's, which are the same in a seat. Every
//!   turn, launched and resumed, was recorded with `never`, `read-only`, `gpt-6.2-sol` and
//!   `high`, as at 0.177.4.
//!
//! Outside those groups, one change reached a seat's window. `tui_multi_backend` is on by
//! default since `32734e51a9`: a client signed in with ChatGPT adds the account's Codex Cloud
//! tasks to the list that `/agents` opens, where whoever sits at the window could open one.
//! The model's thread tools stay on the local conversations
//! (`tui/src/app/app_server_events.rs`). Run so, 0.179.0 asked
//! `codex-cloud-backend.chatgpt.com` once the list was open and 0.177.4 did not, so the
//! profile sets `tui_multi_backend = false`; the live check opens the list and has a control
//! without the setting. Two more changes need none: the client now closes its tool server's
//! input as it sends `SIGTERM`, and kills it 2 seconds later (`142cc38efc`), and
//! `campaign-seat` still leaves its seat (`tests/running.rs`); and the year's recap
//! (`4c4bec5c32`) is offered only to a session started with no prompt, never to a seat's. The
//! sources named above for tools, ancestor discovery, folder trust and the shared sign-in
//! still read as described there. The source at `rust-v0.179.0` still reads every key the
//! profile writes, with the same values: the keys and their types are unchanged between the
//! tags (`config/src/config_toml.rs`, `types.rs`, `mcp_types.rs` and `skills_config.rs`), each
//! is still used, and every `[features]` key but `tui_multi_backend` keeps its stage and its
//! default.
//!
//! The client also calls the model by itself, on the plan's quota, in short-lived threads
//! without tools that the table never sees. Two such calls come near a seat, both as at
//! 0.177.4:
//!
//! - *The title.* The first prompt of a conversation that has no name is sent for a title
//!   (`tui/src/app/thread_routing.rs`, `handle_active_thread_event`), and no setting stops it:
//!   one call for each fresh conversation, none for a resumed one, as in the requests kept
//!   from the live check of 2026-12-21. It goes to `gpt-5.6-luna` at low effort only where the
//!   client's catalog lists that model (`tui/src/app/thread_title.rs`). A seat's catalog lists
//!   the seat's model alone, so the title is asked of that, at the profile's effort. The live
//!   check showed `gpt-6.2-sol` at `high`, but it replaces the provider, which by itself rules
//!   `gpt-5.6-luna` out; on the subscription route, the model rests on the source.
//! - *The recap* (`tui/src/app/recap.rs`). The client asks for a recap of the conversation once
//!   it has three completed turns, a resumed conversation's earlier ones among them, and 30
//!   minutes have passed since the later of its terminal losing focus and its last turn's end,
//!   unless a turn is running, as one is during a held wait. It goes to the seat's model at the
//!   profile's effort. `[tui] auto_recap = false` stops it. The profile does not set that: its
//!   control in the live check would have to wait the 30 minutes.
//!
//!   A client takes its terminal to have focus until told otherwise (`tui/src/tui.rs`). The
//!   table's tmux servers read no configuration, and tmux 3.6 leaves `focus-events` off, so
//!   they ask the owner's terminal for no focus reports. Yet when the owner detaches with
//!   Ctrl-b d, as the table says to, tmux itself reports lost focus to the window on show, if
//!   that window was also on show when they attached. Measured on 2026-12-21, going to
//!   another window, detaching from one and closing the terminal reported nothing. So a seat
//!   can make the call in the table's own windows after such a detach, and not in one nobody
//!   attached to; a seat started by hand can in any terminal that reports focus. Three
//!   sessions of 0.179.0 with a seat's profile showed the first two that day, against a
//!   stand-in model, in tmux servers started as the table's are: after three turns, the one
//!   attached to and detached from asked for a recap 30 minutes later, and neither the one
//!   never attached to nor one detached from with `auto_recap = false` did in 32.
//!
//! `scripts/check-clients codex --no-record` passed on 0.179.0 on 2026-12-21, its paused
//! runs showing the words the README records for a usage limit and a refused sign-in. The
//! next live run confirms the subscription route.

use crate::private;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The integration manifest (AGENT-05): the one version of each client whose launch
/// profile this admission was written and checked with, and the model and effort that
/// profile sets for every seat's session, so that no client's default chooses them. Any
/// other version is refused, so a client update cannot silently change how a seat's
/// session runs or bills; the pin moves only after a live check of the new version with
/// its launch profile.
pub const PINNED: [Pin; 2] = [
    Pin {
        client: Client::ClaudeCode,
        version: "2.1.353",
        model: "opus",
        effort: "high",
    },
    Pin {
        client: Client::Codex,
        version: "0.179.0",
        model: "gpt-6.2-sol",
        effort: "high",
    },
];

/// One client's entry in the integration manifest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin {
    pub client: Client,
    /// The one version the table admits.
    pub version: &'static str,
    /// The model every seat's session plays on, as the client's launch profile names it.
    pub model: &'static str,
    /// The reasoning effort every seat's session plays at, as the profile names it.
    pub effort: &'static str,
}

/// The one tool server a seat's session has.
const SERVER: &str = "campaign-seat";

/// The variable through which a launched session's client gives the seat's tool server
/// the admission its launcher recorded.
const ADMISSION: &str = "CAMPAIGN_SEAT_ADMISSION";

/// How long a seat's tool call may run: a wait lasts until something reaches the seat.
const TOOL_TIMEOUT_SECONDS: u64 = 24 * 60 * 60;

/// What a seat's session is first asked.
pub const OPENING: &str = "Take your seat at the table: call get_context.";

/// What a seat's session is asked when it is brought back to the table after its wait
/// was broken.
pub const RESUMING: &str = "Return to the table: call get_context.";

/// How the owner closes a Claude Code seat's session. 2.1.346 has no way to keep `/exit`
/// or `/quit` while `--disable-slash-commands` turns every other command off.
const CLAUDE_CODE_CLOSES: &str = "It has no slash commands, so close it with Ctrl-C twice.";

/// The owner's environment a session inherits. Everything else is left out: `HOME`, the
/// XDG base folders and the runtime folder are the session's own instead, the session bus
/// is none, and `TMPDIR` falls back to the system's. Neither display is inherited: what
/// the client runs, such as Claude Code's URL-handler setup calling `xprop`, would
/// otherwise reach the owner's desktop.
const INHERITED: [&str; 12] = [
    "USER",
    "LOGNAME",
    "PATH",
    "SHELL",
    "LANG",
    "LANGUAGE",
    "LC_ALL",
    "LC_CTYPE",
    "LC_MESSAGES",
    "TERM",
    "COLORTERM",
    "TERMINFO",
];

/// The session bus a session is given: a socket in its runtime folder that nothing listens
/// on.
const NO_SESSION_BUS: &str = "no-session-bus";

/// The longest messaging socket Claude Code 2.1.346 keeps in a session's runtime folder: a
/// process number of up to seven digits. A runtime folder whose socket path would be this
/// long or longer is not used; see `docs/what-clients-do-at-a-seat.md`.
const MESSAGING_SOCKET: &str = "cc-socks/4194304.sock";
const SOCKET_PATH_MAX: usize = 104;

/// The XDG base folders a client's process gets inside its own home, where the XDG Base
/// Directory specification puts them under `HOME`.
const XDG_FOLDERS: [(&str, &str); 4] = [
    ("XDG_CONFIG_HOME", ".config"),
    ("XDG_DATA_HOME", ".local/share"),
    ("XDG_STATE_HOME", ".local/state"),
    ("XDG_CACHE_HOME", ".cache"),
];

/// Variables that choose who a request bills or where it goes: named when the owner's
/// environment has them, and never inherited.
const ROUTES: [&str; 22] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_PROFILE",
    "ANTHROPIC_CONFIG_DIR",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "CLAUDE_CONFIG_DIR",
    "AWS_BEARER_TOKEN_BEDROCK",
    "OPENAI_API_KEY",
    "OPENAI_BASE_URL",
    "CODEX_API_KEY",
    "CODEX_HOME",
    "AZURE_OPENAI_API_KEY",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "ALL_PROXY",
    "https_proxy",
    "http_proxy",
    "all_proxy",
];

/// An official client that plays a seat with the owner's subscription. Records name it
/// as its launch options do: `claude` or `codex`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Client {
    #[serde(rename = "claude")]
    ClaudeCode,
    #[serde(rename = "codex")]
    Codex,
}

impl Client {
    pub const ALL: [Client; 2] = [Client::ClaudeCode, Client::Codex];

    /// The client a launch option names: `claude` or `codex`.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|client| client.name() == name)
    }

    /// Its program, and its name in launch options.
    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude",
            Self::Codex => "codex",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
        }
    }

    /// The variable that points the client at its home.
    fn home_variable(self) -> &'static str {
        match self {
            Self::ClaudeCode => "CLAUDE_CONFIG_DIR",
            Self::Codex => "CODEX_HOME",
        }
    }

    /// The command that signs the client's home in with the owner's subscription.
    fn login(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude auth login",
            Self::Codex => "codex login",
        }
    }

    /// The command that signs in the seats' home of the table whose private data folder
    /// is `data`, as the owner types it.
    pub fn sign_in(self, data: &Path) -> String {
        format!(
            "{}={} {}",
            self.home_variable(),
            shell_word(data.join("clients").join(self.name()).display()),
            self.login()
        )
    }

    /// Its entry in the integration manifest.
    pub fn pin(self) -> Pin {
        PINNED
            .into_iter()
            .find(|pin| pin.client == self)
            .expect("Every client is pinned")
    }

    /// Why `version` may not play, and what the owner can do, unless it is the pinned one.
    fn unpinned(self, version: &str) -> Option<(String, String)> {
        let pinned = self.pin().version;
        (version != pinned).then(|| {
            (
                format!(
                    "This table admits {title} {pinned} alone, the version its launch profile \
                     was checked with; {version} is installed.",
                    title = self.title()
                ),
                format!(
                    "Move the table's pin to {title} {version} by the steps under \"Moving a \
                     pin\" in the table's checkout, docs/agents/clients.md; they include a \
                     live check of {version} with its launch profile.",
                    title = self.title()
                ),
            )
        })
    }

    /// Where the account's setting for charges past the plan is.
    fn usage_setting(self) -> &'static str {
        match self {
            Self::ClaudeCode => {
                "extra usage (usage credits) at claude.ai, Settings > Usage: keep it off"
            }
            Self::Codex => {
                "credits at chatgpt.com, Settings > Usage: keep the balance at zero and \
                 automatic reload off"
            }
        }
    }
}

/// The owner's machine, as admission sees it.
#[derive(Clone, Debug)]
pub struct Host {
    /// The owner's environment.
    pub env: Vec<(OsString, OsString)>,
    /// Where machine-wide settings are found: `/` but in tests.
    pub root: PathBuf,
    /// The table's private data folder, which holds the clients' homes.
    pub data: PathBuf,
    /// The clock that dates the owner's records.
    pub clock: crate::Clock,
}

impl Host {
    /// This machine, with the table's private data in `data`.
    pub fn this(data: &Path) -> Self {
        Self {
            env: std::env::vars_os().collect(),
            root: PathBuf::from("/"),
            data: data.to_owned(),
            clock: crate::Clock::system(),
        }
    }

    fn var(&self, name: &str) -> Option<&OsString> {
        self.env
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }

    /// The folder `client` plays seats from. For Codex it is the clients' root, which
    /// keeps the owner's one sign-in; each seat plays from its own home inside it.
    pub fn home(&self, client: Client) -> PathBuf {
        self.data.join("clients").join(client.name())
    }

    /// The home `client` runs from for the launcher's own checks of it, beside the folder
    /// it plays seats from. A seat's session runs from its seat's folder instead.
    pub fn process_home(&self, client: Client) -> PathBuf {
        self.data
            .join("clients")
            .join(format!("{}-home", client.name()))
    }

    /// The home the session of the seat whose launch file is `launch` plays from. Codex
    /// gives its model tools that list and read every conversation in its home, so each
    /// Codex seat has a home of its own, one per table and seat, which that seat's later
    /// Codex controllers share; Claude Code's seats share the client's. Claude Code
    /// 2.1.346 replaces a linked sign-in file with its own at a refresh, and a refreshed
    /// token leaves the other homes' copies spent, so separate Claude Code homes cannot
    /// share the owner's one sign-in. The owner's decision of 2026-12-12 keeps the shared
    /// home as a known limitation, to revisit before #17's private rehearsal: a seat's
    /// client process can reach the other seats' transcripts there, and only its tool list
    /// stops it. See `docs/what-clients-do-at-a-seat.md`.
    pub fn seat_home(&self, client: Client, launch: &Path) -> PathBuf {
        match client {
            Client::ClaudeCode => self.home(client),
            Client::Codex => self.home(client).join("seats").join(seat_key(launch)),
        }
    }

    /// The client's program, found on the owner's `PATH`.
    fn program(&self, client: Client) -> Option<PathBuf> {
        let path = self.var("PATH")?;
        std::env::split_paths(path)
            .map(|folder| folder.join(client.name()))
            .find(|candidate| {
                candidate
                    .metadata()
                    .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            })
    }

    /// The environment a process of `client` gets when it plays from the client home
    /// `home` and runs from `own`: the allowlist, and the client's own.
    ///
    /// `own` is the process's `HOME`, with its XDG folders inside it, so neither the
    /// client nor anything it runs reads the owner's shell startup files, Git or GitHub
    /// sign-ins, or other configuration. A seat's session runs from its seat's folder,
    /// which is its working folder too: Claude Code looks for project settings, skills
    /// and ignore files in each folder above its working folder up to `HOME`, so a `HOME`
    /// elsewhere would let it look into the owner's home above the table's data. Git
    /// looks no higher than `own`.
    ///
    /// `runtime` is the process's runtime folder, where its session bus address points at
    /// a socket nothing listens on.
    fn session_env(
        &self,
        client: Client,
        home: &Path,
        own: &Path,
        runtime: &Path,
    ) -> Vec<(OsString, OsString)> {
        let mut env: Vec<(OsString, OsString)> = self
            .env
            .iter()
            .filter(|(key, _)| INHERITED.iter().any(|kept| key == kept))
            .cloned()
            .collect();
        env.push((client.home_variable().into(), home.into()));
        env.push(("HOME".into(), own.into()));
        for (variable, folder) in XDG_FOLDERS {
            env.push((variable.into(), own.join(folder).into()));
        }
        if let Some(above) = own.parent() {
            env.push(("GIT_CEILING_DIRECTORIES".into(), above.into()));
        }
        // Not the owner's runtime folder or session bus: see
        // `docs/what-clients-do-at-a-seat.md`.
        env.push(("XDG_RUNTIME_DIR".into(), runtime.into()));
        env.push((
            "DBUS_SESSION_BUS_ADDRESS".into(),
            format!("unix:path={}", runtime.join(NO_SESSION_BUS).display()).into(),
        ));
        if client == Client::ClaudeCode {
            for (key, value) in [
                // No Anthropic profile can take over the billing of a lapsed sign-in.
                (
                    "ANTHROPIC_CONFIG_DIR",
                    home.join("profiles").into_os_string(),
                ),
                ("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1".into()),
                // Not CLAUDE_CODE_SKIP_PROMPT_HISTORY: in 2.1.346 it also stops the
                // session's transcript, which `--resume` needs. See "One prompt history"
                // in `docs/what-clients-do-at-a-seat.md`.
                ("CLAUDE_CODE_DISABLE_CLAUDE_MDS", "1".into()),
                ("ENABLE_CLAUDEAI_MCP_SERVERS", "false".into()),
                ("DISABLE_AUTOUPDATER", "1".into()),
                // A wait stays in the turn that called it, however long it takes.
                ("CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS", "0".into()),
                // With tool search on, the client offers the model a placeholder tool of
                // its own beside the seat's.
                ("ENABLE_TOOL_SEARCH", "false".into()),
                // The subscription route's `advisor` tool: see
                // `docs/what-clients-do-at-a-seat.md`.
                ("CLAUDE_CODE_DISABLE_ADVISOR_TOOL", "1".into()),
                // No prompt suggestions: each is a model call after the turn, which the
                // table never sees. The variable outranks the `promptSuggestionEnabled`
                // setting. See `docs/what-clients-do-at-a-seat.md`.
                ("CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION", "false".into()),
                // No name for the session: a model call beside its turns, on the
                // subscription very likely to a small model. The variable also stops the
                // client from setting the terminal's title or reporting its status there,
                // which the table reads nowhere. See `docs/what-clients-do-at-a-seat.md`.
                ("CLAUDE_CODE_DISABLE_TERMINAL_TITLE", "1".into()),
                // No plugin marketplace registers itself in the seats' home.
                (
                    "CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL",
                    "1".into(),
                ),
            ] {
                env.push((key.into(), value));
            }
        }
        env
    }

    /// The route variables the owner's environment has, which no session inherits.
    pub fn left_out(&self) -> Vec<String> {
        ROUTES
            .iter()
            .filter(|name| self.var(name).is_some())
            .map(|name| (*name).to_owned())
            .collect()
    }
}

/// Whether a client may play seats now, and what the owner can do if not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Readiness {
    pub client: Client,
    pub version: Option<String>,
    /// Ready to play: every check passed.
    pub ready: bool,
    /// What was found, check by check.
    pub found: Vec<String>,
    /// Why it may not play, if it may not.
    pub refused: Vec<String>,
    /// What the owner can do about it.
    pub fix: Vec<String>,
}

impl Readiness {
    fn new(client: Client) -> Self {
        Self {
            client,
            version: None,
            ready: false,
            found: Vec::new(),
            refused: Vec::new(),
            fix: Vec::new(),
        }
    }

    fn refuse(&mut self, why: String, fix: Option<String>) {
        self.refused.push(why);
        self.fix.extend(fix);
    }

    /// The result in words, for the owner.
    pub fn report(&self) -> String {
        let version = self.version.as_deref().unwrap_or("not found");
        let mut out = format!(
            "{} ({version}): {}\n",
            self.client.title(),
            if self.ready { "ready" } else { "not ready" }
        );
        for line in &self.found {
            out.push_str(&format!("  - {line}\n"));
        }
        for line in &self.refused {
            out.push_str(&format!("  ! {line}\n"));
        }
        for line in &self.fix {
            out.push_str(&format!("  > {line}\n"));
        }
        out
    }
}

/// The owner's confirmation that the account allows no charges past the plan, for one
/// version of the client.
#[derive(Serialize, Deserialize)]
struct Confirmed {
    version: String,
    seconds: u64,
}

/// Check whether `client` may play seats on `host` now.
pub fn readiness(client: Client, host: &Host) -> Readiness {
    let mut ready = Readiness::new(client);
    let home = host.home(client);
    let Some(program) = host.program(client) else {
        ready.refuse(
            format!("{} is not installed on PATH.", client.title()),
            Some(format!("Install {} and start again.", client.title())),
        );
        return ready;
    };
    // A client home that does not exist is an error to Codex, not a sign-in to report.
    let own = host.process_home(client);
    if let Err(why) = private::folder(&home).and_then(|()| private::folder(&own)) {
        ready.refuse(why, None);
        return ready;
    }
    let env = host.session_env(client, &home, &own, &own);
    let run = |args: &[&str]| {
        Command::new(&program)
            .args(args)
            .env_clear()
            .envs(env.iter().map(|(key, value)| (key, value)))
            .current_dir(&host.data)
            .stdin(Stdio::null())
            .output()
    };
    // Version and sign-in status: neither starts a model turn.
    match run(&["--version"]) {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            ready.version = Some(match client {
                Client::ClaudeCode => text.split_whitespace().next().unwrap_or("").to_owned(),
                Client::Codex => text.split_whitespace().last().unwrap_or("").to_owned(),
            });
        }
        _ => {
            ready.refuse(
                format!("{} did not report its version.", client.title()),
                None,
            );
            return ready;
        }
    }
    let version = ready.version.clone().unwrap_or_default();
    if let Some((why, fix)) = client.unpinned(&version) {
        ready.refuse(why, Some(fix));
    } else {
        // For the owner alone: no seat is told what plays it.
        let pin = client.pin();
        ready.found.push(format!(
            "Every seat's session plays on {} at {} effort.",
            pin.model, pin.effort
        ));
    }
    match client {
        Client::ClaudeCode => claude(&mut ready, host, &home, &run(&["auth", "status"])),
        Client::Codex => codex(&mut ready, host, &run(&["login", "status"])),
    }
    let left_out = host.left_out();
    if !left_out.is_empty() {
        ready.found.push(format!(
            "Left out of the session's environment: {}.",
            left_out.join(", ")
        ));
    }
    match std::fs::read_to_string(home.join("no-extra-usage.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Confirmed>(&text).ok())
    {
        Some(confirmed) if confirmed.version == version => ready.found.push(format!(
            "You confirmed no charges past the plan for {} {version}.",
            client.title()
        )),
        _ => ready.refuse(
            format!(
                "{} cannot show whether the account allows charges past the plan, so the \
                 table cannot check it.",
                client.title()
            ),
            Some(format!(
                "Check {}. Then record it: campaign-table --confirm-no-extra-usage {}",
                client.usage_setting(),
                client.name()
            )),
        ),
    }
    match std::fs::read_to_string(checked_path(client, host))
        .ok()
        .and_then(|text| serde_json::from_str::<Checked>(&text).ok())
    {
        Some(checked) if checked.version != version => ready.refuse(
            format!(
                "{title} passed scripts/check-clients with {title} {}; {version} is installed.",
                checked.version,
                title = client.title()
            ),
            Some(check_clients(client)),
        ),
        Some(checked) => match launch_profile(client) {
            Ok(profile) if profile.fingerprint() == checked.fingerprint => {
                ready.found.push(format!(
                    "{} {version} passed scripts/check-clients with this launch profile.",
                    client.title()
                ));
            }
            Ok(_) => ready.refuse(
                format!(
                    "{} passed scripts/check-clients with another launch profile than the \
                     one this table gives its seats.",
                    client.title()
                ),
                Some(check_clients(client)),
            ),
            Err(why) => ready.refuse(why, None),
        },
        None => ready.refuse(
            format!(
                "{} has not passed scripts/check-clients, the checks of the client with a \
                 stand-in model, on this machine.",
                client.title()
            ),
            Some(check_clients(client)),
        ),
    }
    ready.ready = ready.refused.is_empty();
    ready
}

/// Claude Code's sign-in and machine-wide settings.
fn claude(ready: &mut Readiness, host: &Host, home: &Path, status: &std::io::Result<Output>) {
    for file in managed_files(&host.root.join("etc/claude-code")) {
        claude_settings(ready, &file, Settings::Managed);
    }
    // Every session loads the seats' home's own settings (`--setting-sources user`).
    let settings = home.join("settings.json");
    if settings.exists() {
        claude_settings(ready, &settings, Settings::Seats);
    }
    let login = format!(
        "Sign the seats' home in with your Claude subscription (not the Console): {}",
        Client::ClaudeCode.sign_in(&host.data)
    );
    let status = match status {
        Ok(out) => serde_json::from_slice::<Value>(&out.stdout).ok(),
        Err(_) => None,
    };
    let Some(status) = status else {
        ready.refuse(
            "Claude Code's sign-in status could not be read.".to_owned(),
            None,
        );
        return;
    };
    if status["loggedIn"] != true {
        ready.refuse(
            "The seats' Claude Code home is not signed in.".to_owned(),
            Some(login),
        );
        return;
    }
    let method = status["authMethod"].as_str().unwrap_or("unknown");
    let provider = status["apiProvider"].as_str().unwrap_or("unknown");
    if method != "claude.ai" || provider != "firstParty" {
        ready.refuse(
            format!(
                "Claude Code would sign in through {method} with {provider}, not a Claude \
                 subscription; that can bill by use."
            ),
            Some(login),
        );
        return;
    }
    if status["configDirectory"].as_str().map(Path::new) != Some(home) {
        ready.refuse(
            "Claude Code did not use the seats' own home, so the session would not be \
             isolated."
                .to_owned(),
            None,
        );
        return;
    }
    ready.found.push(format!(
        "Signed in with a Claude subscription{}.",
        status["subscriptionType"]
            .as_str()
            .map_or(String::new(), |plan| format!(" ({plan})"))
    ));
    let owners = host
        .var("ANTHROPIC_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            host.var("HOME")
                .map(|home| PathBuf::from(home).join(".config/anthropic"))
        });
    // The session's own profile folder must hold no profile that could sign it in.
    let profiles = home.join("profiles");
    let held = std::fs::read_dir(&profiles).is_ok_and(|mut entries| entries.next().is_some());
    if held {
        ready.refuse(
            format!(
                "The seats' Anthropic profiles folder, {}, holds Anthropic profiles, which \
                 could sign a session in another way.",
                profiles.display()
            ),
            Some(format!("Empty {}.", profiles.display())),
        );
    } else if owners.is_some_and(|folder| {
        folder.join("configs").exists() || folder.join("active_config").exists()
    }) {
        ready.found.push(
            "Your Anthropic profiles are out of the session's reach: its own profile folder \
             is empty."
                .to_owned(),
        );
    }
}

/// How long, in days, Claude Code keeps a session's transcript in the seats' home before
/// its retention sweep deletes it: a century. Every Claude Code seat at every table shares
/// that home, and the sweep, run by any one seat's client, covers every seat's transcripts
/// (30 days by default). Claude Code 2.1.346 refuses 0 and suggests a large number to keep
/// transcripts; `--no-session-persistence`, which it names to write none, would leave a
/// seat nothing to resume.
const KEEP_TRANSCRIPTS_DAYS: u64 = 36_500;

/// What the table writes into the seats' home's own `settings.json`, which every session
/// loads: a Claude subscription's sign-in alone, messages from other Claude Code sessions
/// refused, and transcripts kept for [`KEEP_TRANSCRIPTS_DAYS`]. See
/// `docs/what-clients-do-at-a-seat.md`. Besides these it chooses only a colour theme,
/// [`THEME`], unless the owner has.
fn seats_settings() -> Value {
    json!({
        "forceLoginMethod": "claudeai",
        "crossSessionInbound": "refuse",
        "cleanupPeriodDays": KEEP_TRANSCRIPTS_DAYS,
    })
}

/// The colour theme setting, which the table sets in the seats' home unless the owner has.
const THEME: &str = "theme";

/// Every key the table writes into the seats' home's own settings, in words.
fn seats_settings_keys() -> String {
    let keys: Vec<String> = seats_settings()
        .as_object()
        .expect("An object")
        .keys()
        .cloned()
        .chain([THEME.to_owned()])
        .collect();
    crate::render::list(&keys)
}

/// Keys of Claude Code's settings that could bill a session, route it elsewhere or run
/// commands in it, and what each could do.
const UNSAFE_SETTINGS: [(&str, &str); 10] = [
    (
        "apiKeyHelper",
        "can sign a session in with a key that bills by use",
    ),
    (
        "awsAuthRefresh",
        "can route a session to a provider that bills by use",
    ),
    (
        "awsCredentialExport",
        "can route a session to a provider that bills by use",
    ),
    (
        "gcpAuthRefresh",
        "can route a session to a provider that bills by use",
    ),
    ("otelHeadersHelper", "runs a command in every session"),
    ("hooks", "run commands in every session"),
    ("statusLine", "runs a command in every session"),
    (
        "enabledPlugins",
        "can add tool servers or hooks to every session",
    ),
    ("extraKnownMarketplaces", "can add plugins to every session"),
    (
        "forceLoginOrgUUID",
        "chooses the organization every session bills",
    ),
];

/// Whose Claude Code settings a file holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Settings {
    /// The machine's managed settings, which no session can escape.
    Managed,
    /// The seats' home's own settings, which every session loads. The table writes only
    /// [`seats_settings`] and [`THEME`] there.
    Seats,
}

/// Refuse what `file`, a Claude Code settings file, sets that could bill a session,
/// route it elsewhere or run commands in it.
fn claude_settings(ready: &mut Readiness, file: &Path, whose: Settings) {
    let shown = file.display();
    let source = match whose {
        Settings::Managed => format!("Machine-wide settings in {shown}"),
        Settings::Seats => format!("The seats' Claude Code settings in {shown}"),
    };
    let fix = (whose == Settings::Seats).then(|| {
        format!(
            "Remove it from {shown}; the table writes only {} there.",
            seats_settings_keys()
        )
    });
    if file
        .file_name()
        .is_some_and(|name| name == "managed-mcp.json")
    {
        ready.refuse(
            format!("Machine-wide tool servers in {shown} would join every session."),
            None,
        );
        return;
    }
    let Some(settings) = std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    else {
        ready.refuse(
            format!("{source} cannot be read, so the session's route cannot be checked."),
            fix,
        );
        return;
    };
    for (key, could) in UNSAFE_SETTINGS {
        if settings.get(key).is_some() {
            ready.refuse(format!("{source} set {key}, which {could}."), fix.clone());
        }
    }
    // The table sets it in the seats' home; the machine's outranks it, so it may only
    // keep transcripts as long or longer.
    if let Some(days) = settings
        .get("cleanupPeriodDays")
        .filter(|_| whose == Settings::Managed)
        && days
            .as_f64()
            .is_none_or(|days| days < KEEP_TRANSCRIPTS_DAYS as f64)
    {
        ready.refuse(
            format!(
                "{source} set cleanupPeriodDays to {days}, which outranks the seats' home's \
                 {KEEP_TRANSCRIPTS_DAYS}. Every Claude Code seat shares that home, so one \
                 seat's client would delete every seat's transcripts older than that, other \
                 tables' included."
            ),
            Some(format!(
                "In {shown}, set cleanupPeriodDays to {KEEP_TRANSCRIPTS_DAYS} or more, or \
                 remove it."
            )),
        );
    }
    match settings.get("forceLoginMethod") {
        None => {}
        Some(method) if method == "claudeai" => {}
        Some(_) => ready.refuse(
            format!("{source} set forceLoginMethod to another sign-in than a Claude subscription."),
            fix.clone(),
        ),
    }
    // The seats' sessions take no variable from their settings; the machine's may set
    // only what routes no request.
    if let Some(env) = settings.get("env").and_then(Value::as_object) {
        let routed = env.keys().find(|key| match whose {
            Settings::Managed => ROUTES.contains(&key.as_str()),
            Settings::Seats => true,
        });
        if let Some(variable) = routed {
            ready.refuse(
                format!("{source} set env, which gives every session {variable}."),
                fix,
            );
        }
    }
}

/// Codex's sign-in and machine-wide settings.
fn codex(ready: &mut Readiness, host: &Host, status: &std::io::Result<Output>) {
    // Requirements can also name another model catalog or switch tools back on.
    for file in [
        "etc/codex/managed_config.toml",
        "etc/codex/config.toml",
        "etc/codex/requirements.toml",
    ] {
        let file = host.root.join(file);
        if file.exists() {
            ready.refuse(
                format!(
                    "Machine-wide Codex settings in {} apply to every session, and the table \
                     cannot check where they route it or which tools they give it.",
                    file.display()
                ),
                None,
            );
        }
    }
    let login = format!(
        "Sign the seats' home in with ChatGPT: {}",
        Client::Codex.sign_in(&host.data)
    );
    let Ok(out) = status else {
        ready.refuse("Codex's sign-in status could not be read.".to_owned(), None);
        return;
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    seat_sign_ins(ready, &host.home(Client::Codex));
    if text.contains("Logged in using ChatGPT") && out.status.success() {
        ready.found.push("Signed in with ChatGPT.".to_owned());
        // Said only when the home's own configuration says so; the launcher writes it.
        if forces_chatgpt(&host.home(Client::Codex)) {
            ready
                .found
                .push("API-key sign-in is forced off in the seats' Codex home.".to_owned());
        }
    } else if text.contains("Not logged in") {
        ready.refuse(
            "The seats' Codex home is not signed in.".to_owned(),
            Some(login),
        );
    } else if text.contains("API key") {
        ready.refuse(
            "Codex is signed in with an API key, which bills by use.".to_owned(),
            Some(login),
        );
    } else {
        ready.refuse(
            "Codex is not signed in with ChatGPT.".to_owned(),
            Some(login),
        );
    }
}

/// Check that every Codex seat's home under `root` is signed in by the owner's one sign-in
/// in `root`, through a link to it, and by nothing else.
fn seat_sign_ins(ready: &mut Readiness, root: &Path) {
    let credential = root.join("auth.json");
    let mut homes: Vec<PathBuf> = std::fs::read_dir(root.join("seats"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    homes.sort();
    let mut linked = 0;
    for home in &homes {
        let link = home.join("auth.json");
        match std::fs::read_link(&link) {
            Ok(target) if target == credential => linked += 1,
            // A home whose seat has not started yet holds no sign-in.
            _ if std::fs::symlink_metadata(&link).is_err() => {}
            _ => ready.refuse(
                format!(
                    "The Codex seat's home {} is signed in another way than your one sign-in: \
                     {} is not a link to {}.",
                    home.display(),
                    link.display(),
                    credential.display()
                ),
                Some(format!(
                    "Remove {}; the launcher links it again to your sign-in.",
                    link.display()
                )),
            ),
        }
    }
    if linked > 0 && linked == homes.len() {
        ready.found.push(format!(
            "Every Codex seat's home ({linked}) is signed in by your one sign-in."
        ));
    }
}

/// Whether the Codex home `home`'s own configuration forces ChatGPT sign-in, so that no
/// API key signs a session in.
fn forces_chatgpt(home: &Path) -> bool {
    std::fs::read_to_string(home.join("config.toml")).is_ok_and(|text| {
        text.lines()
            .map(str::trim)
            .take_while(|line| !line.starts_with('['))
            .filter_map(|line| line.split_once('='))
            .any(|(key, value)| {
                key.trim() == "forced_login_method" && value.trim() == "\"chatgpt\""
            })
    })
}

/// Claude Code's machine-wide settings files that exist under `folder`.
fn managed_files(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = ["managed-settings.json", "managed-mcp.json"]
        .iter()
        .map(|name| folder.join(name))
        .filter(|file| file.exists())
        .collect();
    if let Ok(entries) = std::fs::read_dir(folder.join("managed-settings.d")) {
        let mut more: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        more.sort();
        files.extend(more);
    }
    files
}

/// Record the owner's confirmation that `client`'s account allows no charges past the
/// plan, for the version installed now.
pub fn confirm_no_extra_usage(client: Client, host: &Host) -> Result<String, String> {
    let checked = readiness(client, host);
    let Some(version) = checked.version.clone() else {
        return Err(checked.report());
    };
    // Each confirmation holds for one version, and only a pinned version may play.
    if let Some((why, fix)) = client.unpinned(&version) {
        return Err(format!("Nothing was recorded. {why} {fix}"));
    }
    let home = host.home(client);
    private::folder(&home)?;
    private::write(
        &home.join("no-extra-usage.json"),
        &serde_json::to_string(&Confirmed {
            version: version.clone(),
            seconds: host.clock.unix_seconds(),
        })
        .expect("JSON"),
    )?;
    Ok(format!(
        "Recorded: {} {version} plays seats with no charges past the plan. Record it again \
         after the client updates, and whenever the account's setting changes.",
        client.title()
    ))
}

/// What `scripts/check-clients` records once the opt-in checks of a client pass: the
/// version they ran and the fingerprint of the launch profile they ran it with.
#[derive(Serialize, Deserialize)]
struct Checked {
    version: String,
    fingerprint: String,
    seconds: u64,
}

/// What the owner runs to check `client` and record it.
fn check_clients(client: Client) -> String {
    format!(
        "Run scripts/check-clients {} from the table's checkout; it records the check once \
         it passes.",
        client.name()
    )
}

/// Where the record of `client`'s check is: in the client's root home.
fn checked_path(client: Client, host: &Host) -> PathBuf {
    host.home(client).join("client-check.json")
}

/// Record that the opt-in checks of `client` passed with the installed version and the
/// launch profile this table gives it. `scripts/check-clients` records it, only once the
/// checks pass.
pub fn record_client_check(client: Client, host: &Host) -> Result<String, String> {
    let checked = readiness(client, host);
    let Some(version) = checked.version.clone() else {
        return Err(checked.report());
    };
    if let Some((why, fix)) = client.unpinned(&version) {
        return Err(format!("Nothing was recorded. {why} {fix}"));
    }
    let fingerprint = launch_profile(client)?.fingerprint();
    private::folder(&host.home(client))?;
    private::write(
        &checked_path(client, host),
        &serde_json::to_string(&Checked {
            version: version.clone(),
            fingerprint: fingerprint.clone(),
            seconds: host.clock.unix_seconds(),
        })
        .expect("JSON"),
    )?;
    Ok(format!(
        "Recorded: {} {version} passed scripts/check-clients with launch profile {}.",
        client.title(),
        &fingerprint[..12]
    ))
}

/// The launch profile the table gives a client's seats, as text: for a PC seat and a GM
/// seat, in a prepared scene and in free play, the arguments that start a fresh session
/// and a resumed one, what the owner types
/// into each, the session's environment, and every file and folder the profile writes. A
/// client check holds for the profile it was run with, named by its fingerprint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub text: String,
}

impl Profile {
    /// The SHA-256 of the profile's text, in hex: the same for the same profile, whatever
    /// build of the table computes it, and another for any change to it.
    pub fn fingerprint(&self) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(self.text.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

/// The launch profile the table gives `client`'s seats, written by the launcher's own
/// code for stand-in seats in a scratch folder, then removed. Nothing in it depends on the
/// machine or the owner: the folder's path reads `<data>`, each variable the session
/// inherits reads `<the owner's>`, the seat server `<campaign-seat>`, the admission
/// `<admission>`, and Codex's catalog is the pinned model alone with none of the program's
/// own entries, so the table's overrides are what it shows.
pub fn launch_profile(client: Client) -> Result<Profile, String> {
    let scratch = std::env::temp_dir().join(format!("campaign-profile-{}", crate::key::fresh(8)));
    private::folder(&scratch)?;
    let canonical = std::fs::canonicalize(&scratch).unwrap_or_else(|_| scratch.clone());
    let made = profile_in(client, &canonical);
    let _ = std::fs::remove_dir_all(&canonical);
    made
}

fn profile_in(client: Client, scratch: &Path) -> Result<Profile, String> {
    let host = Host {
        env: INHERITED
            .iter()
            .map(|name| (OsString::from(name), OsString::from("<the owner's>")))
            .collect(),
        root: PathBuf::from("/"),
        data: scratch.to_owned(),
        clock: crate::Clock::manual(),
    };
    let mut text = format!("{} launch profile\n", client.title());
    for (name, role) in [
        ("pc", crate::bridge::Role::Pc),
        ("gm", crate::bridge::Role::Gm),
        ("free-pc", crate::bridge::Role::FreePc),
        ("free-gm", crate::bridge::Role::FreeGm),
    ] {
        let launch = scratch.join(format!("table.{name}.1.seat"));
        let folder = scratch.join(format!("table.seats/{name}-1"));
        private::make_folder(&folder)?;
        let seat = Seat {
            name,
            role,
            launch: &launch,
            folder: &folder,
            bridge: Path::new("<campaign-seat>"),
        };
        let args = write_profile(client, &seat, &host, "<admission>", || {
            Ok(json!({"models": [{"slug": client.pin().model}]}).to_string())
        })?;
        for (start, word) in [(Start::Fresh, "fresh"), (Start::Resumed, "resumed")] {
            let mut args = args.clone();
            let typed = started(client, start, &mut args);
            text.push_str(&format!("{name} {word}: typed {typed:?}\n"));
            for arg in &args {
                text.push_str(&format!("  {:?}\n", arg.to_string_lossy()));
            }
        }
        text.push_str(&format!("{name} environment:\n"));
        let home = host.seat_home(client, &launch);
        // The runtime folder is named for the seat's folder: see `runtime_folder`.
        for (key, value) in host.session_env(client, &home, &folder, Path::new("<runtime>")) {
            text.push_str(&format!(
                "  {}={}\n",
                key.to_string_lossy(),
                value.to_string_lossy()
            ));
        }
    }
    written(scratch, scratch, &mut text)?;
    let path = scratch.to_string_lossy();
    let quoted = toml_string(&path);
    Ok(Profile {
        text: text
            .replace(&quoted[1..quoted.len() - 1], "<data>")
            .replace(path.as_ref(), "<data>"),
    })
}

/// Each folder, file and link under `folder`, in order, added to `text`: a file with its
/// text, a link with its target. The locks the table takes while it changes a file are
/// left out.
fn written(scratch: &Path, folder: &Path, text: &mut String) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("cannot read {}: {error}", folder.display());
    let mut entries = std::fs::read_dir(folder)
        .map_err(failed)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?;
    entries.sort();
    for path in entries {
        let name = path
            .strip_prefix(scratch)
            .unwrap_or(&path)
            .display()
            .to_string();
        let meta = std::fs::symlink_metadata(&path).map_err(failed)?;
        let mode = meta.permissions().mode() & 0o777;
        if meta.is_symlink() {
            let target = std::fs::read_link(&path).map_err(failed)?;
            text.push_str(&format!("link {name} -> {}\n", target.display()));
        } else if meta.is_dir() {
            text.push_str(&format!("folder {name} {mode:o}\n"));
            written(scratch, &path, text)?;
        } else if !(name.rsplit('/').next().unwrap_or("").starts_with('.')
            && name.ends_with(".lock"))
        {
            let content = std::fs::read_to_string(&path).map_err(failed)?;
            text.push_str(&format!("file {name} {mode:o}\n{content}\n"));
        }
    }
    Ok(())
}

/// What the launcher records when it admits a session for a seat: the client and version
/// it checked, and the admission it gives that session's tool server.
#[derive(Serialize, Deserialize)]
struct Admitted {
    client: Client,
    version: String,
    token: String,
}

/// Where the launcher records the admission of the sessions it starts from `folder`.
pub fn admission_path(folder: &Path) -> PathBuf {
    folder.with_extension("admitted")
}

/// Whether the seat server, this process, may serve the seat `launch` names, the launch
/// file `file`. A seat handed to a client is served only to the session its launcher
/// started after the client passed its checks: the admission that launcher gave is in
/// this process's environment. A seat handed to the stand-in is served to the owner
/// driving it by hand, never to a client's session: a session's identifiers are in this
/// process's environment too, as [`unfolded_agent_players::client::session`] reads them.
/// `bridge` is this program, for the owner's message.
pub fn may_serve(launch: &crate::bridge::Launch, file: &Path, bridge: &Path) -> Result<(), String> {
    let seat = crate::table::capitalized(&launch.seat);
    match launch.client {
        Some(client) => {
            let title = client.title();
            let recorded = launch.folder.as_deref().and_then(|folder| {
                std::fs::read_to_string(admission_path(folder))
                    .ok()
                    .and_then(|text| serde_json::from_str::<Admitted>(&text).ok())
            });
            let given = std::env::var(ADMISSION).ok();
            if recorded.is_some_and(|recorded| {
                recorded.client == client && Some(&recorded.token) == given.as_ref()
            }) {
                return Ok(());
            }
            Err(format!(
                "{seat}'s seat is handed to {title}, and its server serves only the session \
                 the launcher starts once {title} passes its checks. Start that session with:\n  \
                 {} --launch {}",
                shell_word(bridge.display()),
                shell_word(file.display())
            ))
        }
        None if unfolded_agent_players::client::session().is_some() => Err(format!(
            "{seat}'s seat is handed to a stand-in you drive by hand, not to an agent \
             session. To have Claude Code or Codex play it, hand it over with =claude or \
             =codex and start its session with campaign-seat --launch."
        )),
        None => Ok(()),
    }
}

/// One seat's role-bound session, ready to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
    pub folder: PathBuf,
    /// What the owner types into the session once it shows its prompt, when the client
    /// is not given it at launch.
    pub typed: Option<&'static str>,
    /// How the owner closes the session, when the client's own way of ending it is off.
    pub closing: Option<&'static str>,
}

impl Session {
    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(&self.args)
            .env_clear()
            .envs(self.env.iter().map(|(key, value)| (key, value)))
            .current_dir(&self.folder);
        command
    }

    /// The session's own runtime folder, in the machine's `/tmp`.
    pub fn runtime(&self) -> Option<PathBuf> {
        self.env
            .iter()
            .find(|(key, _)| key == "XDG_RUNTIME_DIR")
            .map(|(_, value)| PathBuf::from(value))
    }
}

/// What a seat's session is: whom it plays and how its bridge is started.
pub struct Seat<'a> {
    /// A name for the seat's session, unique to its table, seat and controller epoch.
    pub name: &'a str,
    pub role: crate::bridge::Role,
    /// The launch file its bridge reads.
    pub launch: &'a Path,
    /// The seat's folder for this controller epoch.
    pub folder: &'a Path,
    /// The bridge program.
    pub bridge: &'a Path,
}

/// How a seat's session starts.
#[derive(Clone, Copy)]
enum Start {
    /// A new conversation, asked to take its seat.
    Fresh,
    /// The seat's last conversation in its folder, continued.
    Resumed,
}

/// Write `seat`'s profile for `client` and give the session that plays it. Nothing is
/// written for a client that is not ready.
pub fn prepare(client: Client, seat: &Seat, host: &Host) -> Result<Session, Readiness> {
    session(client, seat, host, Start::Fresh)
}

/// `seat`'s session for `client` as it last left it: its conversation in the seat's own
/// folder, of this controller epoch, continued with the same profile. Claude Code is
/// asked to return to the table. Codex opens where it stopped, with no prompt, since
/// `codex resume --last` could read one as the name of a session; the owner asks it to
/// return.
pub fn resume(client: Client, seat: &Seat, host: &Host) -> Result<Session, Readiness> {
    session(client, seat, host, Start::Resumed)
}

/// Write `seat`'s profile for `client` and give the session that plays it, started as
/// `start` says.
fn session(client: Client, seat: &Seat, host: &Host, start: Start) -> Result<Session, Readiness> {
    let ready = readiness(client, host);
    if !ready.ready {
        return Err(ready);
    }
    let program = host.program(client).expect("Ready");
    let refuse = |why: String| {
        let mut refused = ready.clone();
        refused.ready = false;
        refused.refused.push(why);
        refused
    };
    let home = host.seat_home(client, seat.launch);
    private::folder(seat.folder).map_err(refuse)?;
    // The seat's tool server serves only a session started with this admission.
    let admitted = Admitted {
        client,
        version: ready.version.clone().unwrap_or_default(),
        token: crate::key::fresh(32),
    };
    let mut args = write_profile(client, seat, host, &admitted.token, || {
        let own = host.process_home(client);
        bundled_models(
            &program,
            &host.session_env(client, &host.home(client), &own, &own),
            seat.folder,
        )
    })
    .map_err(refuse)?;
    let runtime = runtime_folder(client, host, seat.folder).map_err(refuse)?;
    let typed = started(client, start, &mut args);
    private::write(
        &admission_path(seat.folder),
        &serde_json::to_string(&admitted).expect("JSON"),
    )
    .map_err(refuse)?;
    Ok(Session {
        program,
        args,
        env: host.session_env(client, &home, seat.folder, &runtime),
        folder: seat.folder.to_owned(),
        typed,
        closing: match client {
            Client::ClaudeCode => Some(CLAUDE_CODE_CLOSES),
            Client::Codex => None,
        },
    })
}

/// The runtime folder of the sessions `client` plays the seat whose folder is `seat` in: a
/// folder in the machine's `/tmp` named for the seat's folder, that only the owner can
/// open. For Claude Code it must be short enough that Claude Code keeps its messaging
/// socket there: a seat's folder can be too deep for that socket's path, see
/// `docs/what-clients-do-at-a-seat.md`. Codex keeps no such socket. A folder of that name
/// that is not the owner's alone is refused, never used.
fn runtime_folder(client: Client, host: &Host, seat: &Path) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let name: String = Sha256::digest(seat.as_os_str().as_encoded_bytes())
        .iter()
        .take(4)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let folder = host.root.join("tmp").join(format!("seat-{name}"));
    if client == Client::ClaudeCode
        && folder.join(MESSAGING_SOCKET).as_os_str().len() >= SOCKET_PATH_MAX
    {
        return Err(format!(
            "{} is too deep for a session's runtime folder: Claude Code's messaging socket \
             would not fit there.",
            folder.display()
        ));
    }
    match std::fs::DirBuilder::new().mode(0o700).create(&folder) {
        Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => {
            return Err(format!("cannot make {}: {error}", folder.display()));
        }
        _ => {}
    }
    let owner = std::fs::metadata(&host.data)
        .map_err(|error| format!("cannot read {}: {error}", host.data.display()))?
        .uid();
    let meta = std::fs::symlink_metadata(&folder)
        .map_err(|error| format!("cannot read {}: {error}", folder.display()))?;
    if !meta.is_dir() || meta.uid() != owner || meta.permissions().mode() & 0o777 != 0o700 {
        return Err(format!(
            "{} is not a folder only you can open, so no session uses it as its runtime \
             folder. Remove it and start again.",
            folder.display()
        ));
    }
    Ok(folder)
}

/// Write `seat`'s profile for `client` into its home and folder, and give the arguments
/// that start its session. `bundled` gives the model catalog the Codex program ships.
fn write_profile(
    client: Client,
    seat: &Seat,
    host: &Host,
    token: &str,
    bundled: impl FnOnce() -> Result<String, String>,
) -> Result<Vec<OsString>, String> {
    let home = host.seat_home(client, seat.launch);
    match client {
        Client::ClaudeCode => claude_profile(seat, &home, token),
        Client::Codex => {
            let bundled = bundled()?;
            codex_profile(seat, &host.home(client), &home, token, &bundled)
        }
    }
}

/// Change `args` to start the session as `start` says, and give what the owner types into
/// it. Claude Code 2.1.346 sends a prompt given at launch before the seat's tool server
/// has connected, so that turn would reach the model with no tools: the owner types it
/// once the session shows its prompt.
fn started(client: Client, start: Start, args: &mut Vec<OsString>) -> Option<&'static str> {
    match (start, client) {
        (Start::Fresh, Client::ClaudeCode) => Some(OPENING),
        (Start::Fresh, Client::Codex) => {
            args.push(OPENING.into());
            None
        }
        (Start::Resumed, Client::ClaudeCode) => {
            args.push("--continue".into());
            Some(RESUMING)
        }
        (Start::Resumed, Client::Codex) => {
            args.splice(0..0, [OsString::from("resume"), "--last".into()]);
            Some(RESUMING)
        }
    }
}

/// The file in a Claude Code seat's folder that holds its one tool server. The session's
/// command line names it, and [`ROLE_FILE`], from that folder, where the session runs.
/// Measured with `strace` on 2026-12-15: Claude Code 2.1.347, given `--mcp-config` or
/// `--append-system-prompt-file` with a full path and another argument after it, lists
/// every folder from `/` down to that file's, and a seat's folder lies in the owner's home;
/// given a name from its working folder, it lists none above it. 2.1.346 listed none.
/// `tests/pinned_claude.rs` checks it, with a control that names both by full paths.
const MCP_CONFIG_FILE: &str = "mcp.json";

/// The file in a Claude Code seat's folder that holds its part: see [`MCP_CONFIG_FILE`].
const ROLE_FILE: &str = "role.md";

/// Claude Code's profile for `seat`: its one tool server, its part, and the arguments that
/// start it with nothing else on the pinned model and effort, before its first prompt.
fn claude_profile(seat: &Seat, home: &Path, token: &str) -> Result<Vec<OsString>, String> {
    private::folder(&home.join("profiles"))?;
    // Messages from other Claude Code sessions, and other sessions' transcripts: see
    // `docs/what-clients-do-at-a-seat.md`.
    settings_file(&home.join("settings.json"), &seats_settings())?;
    first_run_answered(home, seat.folder)?;
    let mcp = seat.folder.join(MCP_CONFIG_FILE);
    let server = json!({
        "type": "stdio",
        "command": seat.bridge,
        "args": ["--seat", seat.launch],
        "env": {ADMISSION: token},
        "timeout": TOOL_TIMEOUT_SECONDS * 1000,
    });
    private::write(
        &mcp,
        &serde_json::to_string_pretty(&json!({"mcpServers": {SERVER: server}})).expect("JSON"),
    )?;
    private::write(&seat.folder.join(ROLE_FILE), &role_instructions(seat.role))?;
    let pin = Client::ClaudeCode.pin();
    Ok([
        "--model",
        pin.model,
        "--effort",
        pin.effort,
        "--strict-mcp-config",
        "--mcp-config",
        MCP_CONFIG_FILE,
        "--tools",
        "",
        "--allowedTools",
        &format!("mcp__{SERVER}"),
        "--permission-mode",
        "dontAsk",
        "--setting-sources",
        "user",
        "--disable-slash-commands",
        "--append-system-prompt-file",
        ROLE_FILE,
    ]
    .iter()
    .map(OsString::from)
    .collect())
}

/// The model catalog the Codex program `program` ships with, read as a session started
/// with `env` would read it, from `folder`. No model turn starts.
fn bundled_models(
    program: &Path,
    env: &[(OsString, OsString)],
    folder: &Path,
) -> Result<String, String> {
    let out = Command::new(program)
        .args(["debug", "models", "--bundled"])
        .env_clear()
        .envs(env.iter().map(|(key, value)| (key, value)))
        .current_dir(folder)
        .stdin(Stdio::null())
        .output()
        .map_err(|why| format!("Codex's model catalog could not be read: {why}"))?;
    if !out.status.success() {
        return Err("Codex did not give its model catalog.".to_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The seats' model catalog, from `bundled`, the pinned Codex's own: the pinned model alone,
/// whose tools the session calls directly. Codex otherwise runs that model's tools through
/// code mode, whose script runner reaches local files and whose waits poll with model
/// turns, and adds tools of the model's own; the catalog, not the configuration, decides
/// those.
fn seat_models(bundled: &str) -> Result<String, String> {
    let pin = Client::Codex.pin();
    let mut model = serde_json::from_str::<Value>(bundled)
        .ok()
        .and_then(|catalog| {
            catalog["models"]
                .as_array()?
                .iter()
                .find(|model| model["slug"] == pin.model)
                .cloned()
        })
        .ok_or_else(|| {
            format!(
                "Codex {}'s model catalog has no {}, the model every seat plays on.",
                pin.version, pin.model
            )
        })?;
    model["tool_mode"] = json!("direct");
    model["apply_patch_tool_type"] = Value::Null;
    model["supports_search_tool"] = json!(false);
    model["experimental_supported_tools"] = json!([]);
    Ok(serde_json::to_string(&json!({"models": [model]})).expect("JSON"))
}

/// Codex's profile for `seat`, layered on the seats' home's own configuration: the pinned
/// model and effort, the seats' model catalog made from `bundled`, the seat's part and its
/// one tool server.
fn codex_profile(
    seat: &Seat,
    root: &Path,
    home: &Path,
    token: &str,
    bundled: &str,
) -> Result<Vec<OsString>, String> {
    // The root is where the owner signs in and readiness reads the sign-in.
    private::folder(root)?;
    private::write(&root.join("config.toml"), CODEX_BASE)?;
    private::folder(&root.join("seats"))?;
    private::folder(home)?;
    share_sign_in(root, home)?;
    private::write(&home.join("config.toml"), CODEX_BASE)?;
    let catalog = home.join("seat-models.json");
    private::write(&catalog, &seat_models(bundled)?)?;
    if !forces_chatgpt(home) {
        return Err(format!(
            "cannot force ChatGPT sign-in in {}",
            home.join("config.toml").display()
        ));
    }
    let profile = format!("campaign-{}", seat.name);
    let tools: Vec<String> = crate::bridge::tool_names(seat.role)
        .iter()
        .map(|name| toml_string(name))
        .collect();
    let pin = Client::Codex.pin();
    // Codex matches `[projects.<path>]` via `normalized_project_trust_keys`, trying the
    // canonicalized path first (and solely, once `cwd` is canonicalized on Linux).
    let trusted_folder =
        std::fs::canonicalize(seat.folder).unwrap_or_else(|_| seat.folder.to_path_buf());
    let text = format!(
        "# One seat's session, written by Campaign Unfolded's table.\n\
         model = {}\n\
         model_reasoning_effort = {}\n\
         model_catalog_json = {}\n\
         developer_instructions = {}\n\n\
         [projects.{}]\n\
         trust_level = \"trusted\"\n\n\
         [mcp_servers.{SERVER}]\n\
         command = {}\n\
         args = [\"--seat\", {}]\n\
         env = {{ {ADMISSION} = {} }}\n\
         required = true\n\
         startup_timeout_sec = 30\n\
         tool_timeout_sec = {TOOL_TIMEOUT_SECONDS}\n\
         default_tools_approval_mode = \"approve\"\n\
         enabled_tools = [{}]\n",
        toml_string(pin.model),
        toml_string(pin.effort),
        toml_string(&catalog.to_string_lossy()),
        toml_string(&role_instructions(seat.role)),
        toml_string(&trusted_folder.to_string_lossy()),
        toml_string(&seat.bridge.to_string_lossy()),
        toml_string(&seat.launch.to_string_lossy()),
        toml_string(token),
        tools.join(", ")
    );
    private::write(&home.join(format!("{profile}.config.toml")), &text)?;
    Ok(vec![
        "--profile".into(),
        profile.into(),
        "--cd".into(),
        seat.folder.as_os_str().to_owned(),
    ])
}

/// The key of the seat whose launch file is `launch`, `<table>.<seat>.<epoch>.seat`:
/// `<table>.<seat>`, in letters, digits, `.`, `_` and `-`.
fn seat_key(launch: &Path) -> String {
    let stem = launch
        .file_stem()
        .map_or_else(|| "seat".into(), |stem| stem.to_string_lossy());
    let seat = match stem.rsplit_once('.') {
        Some((seat, epoch)) if epoch.bytes().all(|byte| byte.is_ascii_digit()) => seat,
        _ => &stem,
    };
    seat.chars()
        .enumerate()
        .map(|(at, c)| match c {
            '.' if at > 0 => c,
            c if c.is_ascii_alphanumeric() || c == '_' || c == '-' => c,
            _ => '-',
        })
        .collect()
}

/// Sign the Codex home `home` in with the owner's one sign-in in `root`: its `auth.json`
/// is a link to the root's. Codex 0.179.0 reads through the link, saves a refreshed token
/// onto the link's target by rename, so the link stays, and commits a refresh under a lock
/// beside that target, compared with what it read, as for sessions sharing one home
/// (openai/codex `login/src/auth/storage.rs`, `storage_file.rs`, `storage_commit.rs`).
/// It does so only for credentials kept in a file: a keyring entry is keyed by the home's
/// path, hence `cli_auth_credentials_store = "file"`. A home holding anything else there is
/// refused, never replaced.
fn share_sign_in(root: &Path, home: &Path) -> Result<(), String> {
    let link = home.join("auth.json");
    let credential = root.join("auth.json");
    match std::fs::read_link(&link) {
        Ok(target) if target == credential => Ok(()),
        Err(_) if std::fs::symlink_metadata(&link).is_err() => {
            std::os::unix::fs::symlink(&credential, &link)
                .map_err(|error| format!("cannot link {}: {error}", link.display()))
        }
        _ => Err(format!(
            "{} is not a link to the owner's Codex sign-in, {}; remove it to sign the seat in \
             with that one.",
            link.display(),
            credential.display()
        )),
    }
}

/// The seats' Codex home's own configuration: subscription sign-in only, the OpenAI
/// provider, no shell, web, apps, plugins, subagents, skills or ancestor project
/// discovery, and a read-only sandbox that never asks.
const CODEX_BASE: &str = "# The seats' Codex home, written by Campaign Unfolded's table.
forced_login_method = \"chatgpt\"
cli_auth_credentials_store = \"file\"
model_provider = \"openai\"
approval_policy = \"never\"
sandbox_mode = \"read-only\"
web_search = \"disabled\"
project_doc_max_bytes = 0
project_root_markers = []

[skills]
include_instructions = false

[skills.bundled]
enabled = false

[features]
shell_tool = false
unified_exec = false
apps = false
plugins = false
image_generation = false
multi_agent_v2 = false
view_image = false
sleep_tool = false
goals = false
shell_snapshot = false
# The window's task list would otherwise hold the account's Codex Cloud tasks.
tui_multi_backend = false

# With `multi_agent_v2` off, this keeps subagent tools off whatever the model selects.
[agents]
enabled = false

[tools.experimental_request_user_input]
enabled = false

# The client's own thread tools take this name. A server of that name, which never runs,
# keeps them from becoming a tool server; the client then offers fewer of them.
[mcp_servers.codex_tui]
command = \"false\"
enabled = false
";

/// The instructions a seat's session plays by. They name the game and the seat's part,
/// never who controls it.
pub fn role_instructions(role: crate::bridge::Role) -> String {
    format!(
        "{}\n\nUse only the {SERVER} tools; you have no others. Stay in your part. The table \
         tells you when something needs you, so wait for it rather than asking.\n",
        crate::bridge::instructions(role)
    )
}

/// `text` as a TOML 1.0 basic string. JSON's string escapes match TOML 1.0's except for
/// U+007F (DEL), which JSON leaves unescaped and TOML 1.0 forbids unescaped in basic strings.
fn toml_string(text: &str) -> String {
    serde_json::to_string(text)
        .expect("A string is JSON")
        .replace('\x7f', r"\u007f")
}

/// `word` as one shell word, to show the owner a command they can paste: bare when the
/// shell reads it as itself, single-quoted otherwise. `=` is quoted, so that no word
/// reads as a variable assignment.
pub fn shell_word(word: impl std::fmt::Display) -> String {
    let text = word.to_string();
    if !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+,:@%".contains(c))
    {
        text
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// Merge `wanted` into the JSON settings file at `path`, keeping what else it has, and
/// choose a colour theme unless the owner has, so the session asks for none. The file is
/// read and replaced under its lock, so launchers running at once keep each other's
/// changes.
fn settings_file(path: &Path, wanted: &Value) -> Result<(), String> {
    private::update(path, |text| {
        let mut settings = text
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}));
        for (key, value) in wanted.as_object().expect("An object") {
            settings[key] = value.clone();
        }
        if settings.get(THEME).is_none() {
            settings[THEME] = json!("dark");
        }
        Ok(serde_json::to_string_pretty(&settings).expect("JSON"))
    })
}

/// Answer Claude Code's first-run questions in the seats' home `home`, in its own
/// `.claude.json`: the welcome steps are done, and the seat's `folder` is trusted, so the
/// session starts at its prompt. The file also holds Claude Code's own state and sign-in,
/// which is kept; one that cannot be read is left alone and the session is not started.
fn first_run_answered(home: &Path, folder: &Path) -> Result<(), String> {
    let path = home.join(".claude.json");
    private::update(&path, |text| {
        let mut config = match text {
            None => json!({}),
            Some(text) => serde_json::from_str::<Value>(&text)
                .ok()
                .filter(Value::is_object)
                .ok_or_else(|| format!("cannot read Claude Code's state in {}", path.display()))?,
        };
        config["hasCompletedOnboarding"] = json!(true);
        if !config["projects"].is_object() {
            config["projects"] = json!({});
        }
        let project = &mut config["projects"][folder.to_string_lossy().as_ref()];
        if !project.is_object() {
            *project = json!({});
        }
        project["hasTrustDialogAccepted"] = json!(true);
        Ok(serde_json::to_string_pretty(&config).expect("JSON"))
    })
}

#[cfg(test)]
mod tests {
    use super::{shell_word, toml_string};

    #[test]
    fn a_word_the_shell_reads_as_itself_is_shown_bare_and_any_other_is_quoted() {
        let shown: Vec<String> = [
            "/home/you/.local/share/campaign-unfolded/original-scene.ilse.1.seat",
            "--resume",
            "",
            "/home/you/My Games/table.seat",
            "it's",
            "KEY=value",
            "$HOME",
        ]
        .into_iter()
        .map(shell_word)
        .collect();

        assert_eq!(
            shown,
            [
                "/home/you/.local/share/campaign-unfolded/original-scene.ilse.1.seat",
                "--resume",
                "''",
                "'/home/you/My Games/table.seat'",
                r"'it'\''s'",
                "'KEY=value'",
                "'$HOME'",
            ]
        );
    }

    #[test]
    fn toml_string_escapes_quotes_backslashes_controls_and_del() {
        assert_eq!(toml_string("plain/path"), "\"plain/path\"");
        assert_eq!(toml_string("a\"b\\c"), r#""a\"b\\c""#);
        assert_eq!(toml_string("\x7f"), r#""\u007f""#);
        assert_eq!(
            toml_string("\n\r\t\x00\x1f\x7f"),
            r#""\n\r\t\u0000\u001f\u007f""#
        );
    }
}

# What each pin move rested on

Each record says what a move of a client's [pin](clients.md#moving-a-pin) rested on when it was made, and each finding what was read or measured at the version it names. They are a history: what holds now is in [what each client does at a seat](../what-clients-do-at-a-seat.md) and in `table/src/admission.rs`, which also holds the constants the records name, such as `MCP_CONFIG_FILE` and `INHERITED`. The sources for the Codex seats' shared sign-in are named there too, at `share_sign_in`. A finding continues the record above it. A path that begins `tests/` is in `table/`.

The text of [what each client does at a seat](../what-clients-do-at-a-seat.md) stood in the README until 2026-12-21, so the records below that name the README mean that page.

## Claude Code

### 2.1.346 to 2.1.347, 2026-12-15

The Claude Code pin moved from 2.1.346 to 2.1.347 on 2026-12-15. Checked: `claude --help` prints the same text at both versions; each environment variable, settings key and feature flag the profile sets or the README names occurs in the 2.1.347 program as often as in 2.1.346's, and around the profile's environment variables the program's text differs only in the names stored next to them; Claude Code's changelog entry for 2.1.347 changes none of them. Its one breaking change near the profile, that `~/.claude` instructions stop loading once `CLAUDE_CONFIG_DIR` is set, leaves the seats with none, as `CLAUDE_CODE_DISABLE_CLAUDE_MDS` already did.

The documentation's environment-variable, settings, sessions, CLI and MCP pages, read the same day and not versioned, describe each as before.

The check against a fake model server (`tests/pinned_claude.rs`) then found 2.1.347 listing each folder above the seat's, the owner's home among them, and the profile names its files from the seat's folder since: see `MCP_CONFIG_FILE`.

### 2.1.347 to 2.1.348, 2026-12-15

The Claude Code pin moved from 2.1.347 to 2.1.348 on 2026-12-15, with no live run between. Checked with `scripts/compare-claude-versions 2.1.347 2.1.348`: `claude --help` differs only in the wording of `--allow-account-switch`, which the profile does not use, and no name the table relies on is gone from 2.1.348.

Ten of those names are on a different number of the lines that `strings -n 6` prints from the program, which is what the script counts: `--resume`, `CLAUDE_CODE_OAUTH_TOKEN`, `CLAUDE_CONFIG_DIR`, `HTTP_PROXY`, `XDG_CONFIG_HOME`, `apiKeyHelper`, `enabledPlugins`, `forceLoginMethod`, `forceLoginOrgUUID` and `mcpServers`. For each, the 60 characters on either side of every place it occurs in those lines were compared between the two releases. Where they differ, either other strings are stored next to the name, or 2.1.348 has the name in one place more. `HTTP_PROXY`, `enabledPlugins`, `forceLoginMethod` and `mcpServers` occur as often in both, so only the strings next to them changed.

Each of the other six is in one place more: a new message for `CLAUDE_CODE_OAUTH_TOKEN` (a revoked token), `CLAUDE_CONFIG_DIR` (`~/.claude` instructions no longer loading), `XDG_CONFIG_HOME` (`gh`'s settings folder in a cloud session) and `forceLoginOrgUUID` (a sign-in to an organization the settings do not allow); `apiKeyHelper` stored after `Bearer`; and `--resume` on a line of its own, among the program's machine code.

Of the environment variables the script lists as new or gone, two are names found in both releases, cut one letter late, into the string stored after them: `CLAUDE_CODE_REMOTE_TOOLS_SERVEM` is `CLAUDE_CODE_REMOTE_TOOLS_SERVE`, and `CLAUDE_CODE_MEMORY_API_TOKENA` is `CLAUDE_CODE_MEMORY_API_TOKEN`. The other gone ones, the four `CLAUDE_HOOK_GATE_` names and Python's `ENABLE_USER_SITE`, belong to a Python hook gate that 2.1.347 embeds and 2.1.348 does not. The profile sets none of the new or gone variables, and a session inherits only `INHERITED`.

Claude Code's changelog entry for 2.1.348, read at https://github.com/anthropics/claude-code/blob/074abf576a58922e3430bad3def0553dec5e4ae6/CHANGELOG.md, changes nothing the profile's flags, settings or environment variables do for a seat. Its change to resuming on another account names VS Code and `claude -p`, where a Claude plan's chat would go on with a Console API key; a seat resumes interactively, with `--continue`, on the one sign-in. Its new `CLAUDE_CODE_RESTORE_CONFIG_FROM_BACKUP` acts in `claude -p`. Its change to `dontAsk` mode is for a program that a permission rule allows, run through `xargs`, and a seat has no Bash tool.

The documentation, read the same day and not versioned, at https://code.claude.com/docs/en/env-vars, https://code.claude.com/docs/en/settings, https://code.claude.com/docs/en/settings-reference, https://code.claude.com/docs/en/sessions, https://code.claude.com/docs/en/cli-reference, https://code.claude.com/docs/en/mcp and https://code.claude.com/docs/en/authentication, names none of the variables new in 2.1.348, `CLAUDE_CODE_RESTORE_CONFIG_FROM_BACKUP` among them. It describes each of the profile's flags and settings, its tool server's entry and each Claude Code variable the profile sets as the profile uses them, but for `ANTHROPIC_CONFIG_DIR`, which none of those pages names.

The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.348 as `scripts/check-clients claude --no-record` on 2026-12-15, passed, its full-paths control again listing folders of the owner's home. The next live run confirms the subscription route.

### 2.1.348 to 2.1.349, 2026-12-16

The Claude Code pin moved from 2.1.348 to 2.1.349 on 2026-12-16, with no live run between. Checked with `scripts/compare-claude-versions 2.1.348 2.1.349`: `claude --help` is the same text, and no name the table relies on is gone from 2.1.349.

Eight of those names are on a different number of the lines that `strings -n 6` prints from the program, which is what the script counts: `--resume`, `ANTHROPIC_API_KEY`, `ANTHROPIC_BASE_URL`, `HTTP_PROXY`, `crossSessionInbound`, `enabledPlugins`, `mcpServers` and `subscriptionType`. For each, the 60 characters on either side of every place it occurs in those lines were compared between the two releases. Four occur as often in both, with other strings stored next to them: `ANTHROPIC_API_KEY`, `HTTP_PROXY`, `enabledPlugins` and `subscriptionType`. `--resume` occurs as often too, with one new message beside it, on `claude agents --json`.

`mcpServers` is in one place more, a message about invalid entries in an MCP configuration. `ANTHROPIC_BASE_URL` is in four places more: three messages that say to set it on a runner rather than in a repository's settings, and one pattern that matches the name. A seat never inherits that variable. `crossSessionInbound` is in three places more, all messages that name a message from a session of another config directory as refused or not delivered.

Of the environment variables the script lists as new or gone, the one gone, `CLAUDE_CODE_REMOTE_TOOLS_SERVEM`, is again `CLAUDE_CODE_REMOTE_TOOLS_SERVE` cut one letter late, and both releases have that name. The profile sets none of the twelve new ones, and a session inherits only `INHERITED`.

Claude Code's changelog, read at https://github.com/anthropics/claude-code/blob/6db6a63d593b8ec418e01b68639f16b63ca2f21c/CHANGELOG.md, has no entry for 2.1.349 yet: its newest is 2.1.348. So what changed in 2.1.349 is known here only from the program's strings, which show that a name exists, not what it does.

The documentation, read the same day and not versioned, at https://code.claude.com/docs/en/env-vars, https://code.claude.com/docs/en/settings, https://code.claude.com/docs/en/settings-reference, https://code.claude.com/docs/en/sessions, https://code.claude.com/docs/en/cli-reference, https://code.claude.com/docs/en/mcp and https://code.claude.com/docs/en/authentication, names none of the variables new in 2.1.349. It still names each of the profile's flags and settings, its tool server's entry and each Claude Code variable the profile sets, but for `ANTHROPIC_CONFIG_DIR`, which none of those pages names. Its settings reference says `crossSessionInbound: "refuse"` drops a message from another Claude Code session.

The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.349 as `scripts/check-clients claude --no-record` on 2026-12-16, passed, its full-paths control again listing folders of the owner's home. The next live run confirms the subscription route.

### 2.1.349 to 2.1.351, 2026-12-17

The Claude Code pin moved from 2.1.349 to 2.1.351 on 2026-12-17, with no live run between; 2.1.350 was never pinned. Checked with `scripts/compare-claude-versions 2.1.349 2.1.351`: `claude --help` is the same text, no name the table relies on is gone from 2.1.351, and no environment variable is new or gone.

Two of those names are on a different number of the lines that `strings -n 6` prints from the program: `--resume` (88 to 89) and `firstParty` (22 to 23). Each occurs as often in both releases, 111 and 24 times: only the strings stored next to them are split into lines differently.

Claude Code's changelog, read at https://github.com/anthropics/claude-code/blob/6ddcb4a94cd8e65f335fa2f595f687e28b5d2922/CHANGELOG.md, says only "Bug fixes and reliability improvements" for both 2.1.350 and 2.1.351.

The documentation, read the same day and not versioned, at the same seven pages as the move before, names each Claude Code name the table relies on but these: Codex's `--last`; the fields of `claude auth status` the readiness check reads, `loggedIn`, `apiProvider`, `firstParty` and `subscriptionType`; `hasCompletedOnboarding`, which the table writes into the seats' configuration; and the two feature flags the README names.

It now names `ANTHROPIC_CONFIG_DIR`, which earlier moves found on none of those pages: its environment-variable page says the variable overrides the folder that holds the Anthropic profiles the authentication page describes. That fits the profile's use of it. The profile points it at the seat's own empty `profiles` folder, so that no Anthropic profile can take over a lapsed sign-in's billing. The owner's own value is in `ROUTES`, never inherited.

The words "No conversation found to continue" are in both releases' programs, once each.

The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.351 as `scripts/check-clients claude --no-record` on 2026-12-17, passed, its full-paths control again listing folders of the owner's home. The next live run confirms the subscription route.

### 2.1.351 to 2.1.353, 2026-12-21

The Claude Code pin moved from 2.1.351 to 2.1.353 on 2026-12-21, with no live run between; 2.1.352 was never pinned. Checked with `scripts/compare-claude-versions 2.1.351 2.1.353`: `claude --help` differs only in the wording of `--strict-mcp-config`, which now says that the client's built-in MCP servers stay beside those of `--mcp-config`, and no name the table relies on is gone from 2.1.353. Twenty of those names are on a different number of the lines that `strings -n 6` prints from the program, or occur a different number of times in them. The text around each was compared:

- `--mcp-config` (41) and `subscriptionType` (3) occur as often in both. Beside the first is the new wording of `--strict-mcp-config`.
- `--profile` (25 to 22), `ANTHROPIC_API_KEY` (52 to 51), `ANTHROPIC_AUTH_TOKEN` (21 to 20) and `AWS_BEARER_TOKEN_BEDROCK` (4 to 3) lost sentences of advice on `ant auth login`, on an exported key and on Terraform.
- `--continue` (28 to 29), `--resume` (111 to 113), `--permission-mode` (14 to 15), `--version` (30 to 31), `CLAUDE_CODE_OAUTH_TOKEN` (37 to 38), `mcpServers` (59 to 60), `extraKnownMarketplaces` (33 to 34) and `enabledPlugins` (38 to 48) are in new messages and descriptions: on `claude -p` results, a worktree's session, another sign-in, workspace trust, Node's proxy, a sign-in without access, a runner's servers and the managed setting `pluginRedirects`.
- `CLAUDE_CONFIG_DIR` (32 to 36) is in new messages: that it needs a full path, which the table gives it, on a runner's folder, and on the advisor's setting.
- `HTTPS_PROXY` (54 to 61) and `HTTP_PROXY` (24 to 26) are in new advice and a new script for programs run in the client's sandbox. `DBUS_SESSION_BUS_ADDRESS` (1 to 3) and `XDG_RUNTIME_DIR` (7 to 8) are in new lists of variable names, and `LC_CTYPE` (3 to 5) in the script that records a shell's settings for the Bash tool, which no seat has.

The profile sets none of the new or gone environment variables the script lists, and a session inherits only `INHERITED`. One listed as new, `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFICT`, is a name both releases have, cut a letter late.

The script left out one new variable and one gone one, since it then took two names that differ only in the last three letters of the shorter for one name cut in two places ([#146](https://github.com/joeloverbeck/campaign-unfolded/issues/146)): `CLAUDE_CODE_ENABLE_XAA` is gone, as the changelog says, and `CLAUDE_CODE_ENABLE_DEPRECATED_ADVISOR` is new. The environment-variable page says the second keeps the advisor tool after it turns off, which the advisor's page dates to January 2027. No session inherits it, and the page still says that `CLAUDE_CODE_DISABLE_ADVISOR_TOOL`, which the profile sets, turns the tool off.

Claude Code's changelog, read at https://github.com/anthropics/claude-code/blob/1f121d9cf2ba4c044b5376c8e062e8bc9fa6ac74/CHANGELOG.md, has long entries for 2.1.352 and 2.1.353. None asks for a change to the profile. These come near a seat:

- Skills from MCP servers are generally available. The seat's server offers tools alone, and `--disable-slash-commands` turns every skill off.
- With `--tools ""`, Claude no longer writes made-up tool calls when it has no tools. The check's seat, which has its server's tools, got the same system prompt as on 2.1.351.
- A conversation resumed with `CLAUDE_CODE_DISABLE_AUTO_MEMORY` set no longer saves memories, and two ways to lose the sign-in while it is being renewed are fixed.
- Desktop notifications show the start of Claude's reply on most claude.ai accounts. The terminal page says none leaves tmux unless `allow-passthrough` is on, and the table's own tmux server reads no configuration that turns it on. A seat started by hand in Ghostty or Kitty may show one: `showNotificationPreviews`, which the profile does not set, turns the preview off.
- Some model requests of a subscription with certificate settings of its own go to paths under `/v1/messages/`, and from January 2027 so will some behind a proxy. No session inherits either, and the fake model server answers those paths.

The documentation, read the same day and not versioned, at the same seven pages, leaves out the same names as at the move before, so none is newly documented. Its MCP page names built-in servers, such as `computer-use`, that `--strict-mcp-config` may now leave in. The check's seat was offered none of their tools; only a live run shows what the subscription route offers. The words "No conversation found to continue" are in both releases' programs, once each.

The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.353 as `scripts/check-clients claude --no-record` on 2026-12-21, passed, its full-paths control again listing folders of the owner's home. Its requests were set beside those kept from 2.1.351's check of 2026-12-17. Apart from its version, the client changed two things: the one-token `quota` request before the first turn names Haiku 4.5 in place of the seat's model, and `EndConversation` is described as for a user who asks to end the conversation permanently. The next live run confirms the subscription route.

#### Two calls beside a seat's turns, read at 2.1.353 on 2026-12-21

Beside a seat's turns, Claude Code 2.1.353 made two calls to a model in that check, read on 2026-12-21 ([#152](https://github.com/joeloverbeck/campaign-unfolded/issues/152)). The requests kept from 2.1.351's check hold both too:

- *The title*: a request for a name for the session, from the first line typed. It offers no tools, its system prompt opens "You are naming a coding session", and it asks for one field, `title`. Against the fake model server it went to the seat's own model, `claude-opus-5-5`, at medium effort, twice in a session of one turn. Nobody has seen the request on the subscription. What is known there: the sessions page says it goes to "the small/fast model, normally a Haiku-class model"; and [#152](https://github.com/joeloverbeck/campaign-unfolded/issues/152) records that the client's own totals name Haiku 5.5 in all 35 conversations kept until that day, from 2.1.346 on. In the two of the live run of 2026-12-21 ([#117](https://github.com/joeloverbeck/campaign-unfolded/issues/117)), the amount was the same, with 16 tokens of output. Its effort there is not known.
- *The quota request*: one token, before the first turn, which 2.1.353 sends to `claude-haiku-4-5-20251001` with no effort. The live totals name no Haiku 4.5.

The profile turns the title off with `CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1`. The environment-variable page, read the same day, says that it stops updates of the terminal's title, "also skips the background small/fast-model request that generates a session title", and turns off status reports to the terminal; the sessions page says that a terminal session then gets no title. The table reads neither the terminal's title nor its status, and a seat resumes with `--continue`, not by a title.

With the variable, the check saw no such request, and both turns of the seat's session were those of its control without the variable, but for the session's identifier. The check fails on any request to the model but a turn and the quota request; its control must ask for a title. The next live run shows whether Haiku leaves the client's totals.

### 2.1.353 to 2.1.354, 2026-12-21

The Claude Code pin moved from 2.1.353 to 2.1.354 on 2026-12-21, with no live run between.

**A seat's model changes with it.** The profile asks for `opus`, and 2.1.354 turns that into Opus 5.6 (`claude-opus-5-6`) where 2.1.353 turned it into Opus 5.5. The profile stays as it is: the owner chose "Opus at high effort" for Claude Code seats, with no version ([#11](https://github.com/joeloverbeck/campaign-unfolded/issues/11)). The model configuration page, read the same day, gives `opus` as Opus 5.6 on the Anthropic API. It says that a resumed session keeps its saved model, but for a few cases, and that `--model` chooses another, which the table passes at each start, so a seat that began on Opus 5.5 should go on with Opus 5.6; no run has shown that. To hold a seat on one version, the page gives the full name, such as `claude-opus-5-5`.

Checked with `scripts/compare-claude-versions 2.1.353 2.1.354`: `claude --help` prints the same text, and none of the 72 names the table relies on is gone. Seventeen are on a different number of the lines that `strings -n 6` prints from the program, or occur a different number of times in them. The text around each was compared:

- `--continue` (29), `--profile` (22), `ANTHROPIC_BASE_URL` (45), `ANTHROPIC_PROFILE` (33), `HTTP_PROXY` (26) and `mcpServers` (60) occur as often in both.
- `--allowedTools` (7 to 8), `--permission-mode` (15 to 16), `--tools` (30 to 32) and `--version` (31 to 33) are in new advice on `claude -p`, on another program's command and on a runner's git.
- `ANTHROPIC_API_KEY` (51 to 52), `XDG_CONFIG_HOME` (15 to 16) and `loggedIn` (2 to 3) are in new advice on the `ant` command, and `CLAUDE_CODE_OAUTH_TOKEN` (38 to 39) and `forceLoginOrgUUID` (40 to 43) in new messages on a sign-in from another organization.
- `apiKeyHelper` (40 to 42) is in reworded errors on a key helper, and `firstParty` (24 to 23) in the program's own names.

The profile sets none of the new environment variables the script lists, and a session inherits only `INHERITED`. No page read names a new one. Of the names listed apart, five are cuts, since both programs hold the whole name equally often: `ANTHROPIC_UNIX_SOCKET`, `ANTHROPIC_WORK_SECRET`, `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC`, `CLAUDE_CODE_MARL_SORREL_UNTIL` and `MCP_REQUIRED_KEY_ABSENT`. Two are gone or renamed, since 2.1.354 holds them only inside `CLAUDE_CODE_SESSION_NAMED_BY_PERSON` and `CLAUDE_CODE_TIMED_MODEL_HASHES`: `CLAUDE_CODE_SESSION_NAME` and `CLAUDE_CODE_TIMED_MODEL`. The table uses neither.

Claude Code's changelog, read at https://github.com/anthropics/claude-code/blob/5871ec6ea95113fc2d9de352db98b91eb6a48862/CHANGELOG.md, has a long entry for 2.1.354. None of it asks for a change to the profile. These come near a seat:

- Opus 5.6 is the default Opus, and effort starts at medium on it. The profile gives `--effort high`, and the check's turns went out at high effort.
- Three faults around the sign-in are fixed: an idle session losing its login while a sleeping laptop was briefly awake, every prompt failing once the sign-in expired beside a leftover lock folder, and the plan not being saved after a brief error during sign-in.
- A resumed conversation that is still open in another terminal now gives a notice. A sitting closes a seat's client before it opens another; someone who starts a seat by hand in two terminals may see it.
- Shift+Up and Shift+Down now set the effort in a terminal. A level picked in the session outranks `--effort`, so a stray key in a seat's own window could move the seat off high effort. This was read and not tried.
- The default Opus now requires data retention, except for an organization confirmed for zero retention. A seat's private context goes to that model.
- A conversation that cannot be saved now says so at the first failed save.

The documentation, read the same day and not versioned, at the same seven pages, leaves out the same names as at the move before, so none is newly documented. The words "No conversation found to continue" are in both releases' programs, once each.

The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.354 as `scripts/check-clients claude --no-record` on 2026-12-21, passed, its full-paths control again listing folders of the owner's home. Its requests were set beside those kept from 2.1.353's check of the same day:

- The seat was offered the same six tools, its five and `EndConversation`, and its turns went out at high effort.
- The model's name and what the system prompt says of it changed. The prompt also lost a passage on confirming actions that are hard to reverse and one on original games, and gained one on help with AI development and one on sexual content and edits of real people's pictures.
- The one-token `quota` request still names Haiku 4.5. No request but the turns and this one went out.
- The control that still asks for a title asked twice, of the seat's own model, now `claude-opus-5-6`, at medium effort.

The next live run confirms the subscription route, and that a seat plays on Opus 5.6 there.

### 2.1.354 to 2.1.355, 2026-12-22

The Claude Code pin moved from 2.1.354 to 2.1.355 on 2026-12-22, with no live run between. Checked with `scripts/compare-claude-versions 2.1.354 2.1.355`: `claude --help` prints the same text, and none of the 72 names the table relies on is gone. Two are on a different number of the lines that `strings -n 6` prints from the program, and occur as often in both: `--resume` (113) and `mcpServers` (60). The text around each differs only in the program's own names and in what stands next to them.

No environment variable is new or gone. The one name listed apart, `ANTHROPIC_WORK_SECRETI`, is a cut: both programs hold `ANTHROPIC_WORK_SECRET` once. Claude Code's changelog, read at https://github.com/anthropics/claude-code/blob/50820811acfa1bac3853e9931903fe4904eba719/CHANGELOG.md, says only "Bug fixes and reliability improvements" for 2.1.355. The documentation, read the same day and not versioned, at the same seven pages, leaves out the same names as at the move before, so none is newly documented. The words "No conversation found to continue" are in both releases' programs, once each.

The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.355 as `scripts/check-clients claude --no-record` on 2026-12-22, passed, its full-paths control again listing folders of the owner's home. Its requests were set beside those kept from 2.1.354's check of 2026-12-21, and those of the session that still asks for a title too: they are the same but for identifiers, scratch folders, the date and the client's version. So a seat's turns ask for `claude-opus-5-6` at high effort, the one-token `quota` request still names Haiku 4.5, and the control asked twice for a title, of `claude-opus-5-6` at medium effort. The next live run confirms the subscription route.

### The live run of 2026-12-22, at 2.1.355, and the model's full name

The pin's model changed from the alias `opus` to the full name `claude-opus-5-6` on 2026-12-22, with the client's version, 2.1.355, and the effort, high, as they were. So there were no two releases to compare, and the record above holds for the rest of the profile.

It rests on the sitting of [#118](https://github.com/joeloverbeck/campaign-unfolded/issues/118) that day, the first live run on a release after 2.1.353, which answered what the records above left to one:

- *The model.* The alias [gave two seats of the sitting different versions](../what-clients-do-at-a-seat.md#the-versions-the-table-admits), and Opus 5.6 to both once they were started again. The [model configuration page](https://code.claude.com/docs/en/model-config), read the same day, gives an alias an earlier version on Amazon Bedrock, under an organization's restrictions, and for a saved `opus` with fast mode on, and none of these fits. It says to use the full name to pin a version. The name is that of the Opus the owner [chose](https://github.com/joeloverbeck/campaign-unfolded/issues/105#issuecomment-7952060200).
- *The title.* The client's own records of the sitting [show no name asked for](../what-clients-do-at-a-seat.md#a-name-for-each-session-and-a-quota-request); no request was watched on its way out.

From then on a new Opus reaches the seats only by a change to the pin.

The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.355 with the full name as `scripts/check-clients claude --no-record` on 2026-12-22, passed, its full-paths control again listing folders of the owner's home. A new control runs the same session with `claude-opus-5-5` in place of the profile's model, and the check fails unless its turns ask for that one, as both did. The requests were set beside those kept from the alias's check of the same day, and those of the session that still asks for a title too: they are the same but for identifiers, scratch folders and the date. So a seat's turns ask for `claude-opus-5-6` at high effort, and the check saw the same two kinds beside them:

- *The quota request*, one token before the first turn, to Haiku 4.5 with no effort.
- *The title*, from the control without the profile's variable alone, twice, to `claude-opus-5-6` at medium effort.

The next live run confirms the subscription route, and shows whether every seat plays on the model the profile names.

### 2.1.355 to 2.1.356, 2026-12-22

The Claude Code pin moved from 2.1.355 to 2.1.356 on 2026-12-22, after that day's sitting of [#118](https://github.com/joeloverbeck/campaign-unfolded/issues/118), which ran on 2.1.355. Checked with `scripts/compare-claude-versions 2.1.355 2.1.356`: `claude --help` prints the same text, and none of the 72 names the table relies on is gone. Four are on a different number of the lines that `strings -n 6` prints from the program, and occur as often in both: `DISABLE_AUTOUPDATER` (4), `HTTP_PROXY` (26), `forceLoginOrgUUID` (43) and `mcpServers` (60). The text around the third is the same, and around the others it differs only in what stands next to them.

No environment variable is new or gone, and none is listed apart. Claude Code's changelog, read at https://github.com/anthropics/claude-code/blob/7403d88521ec124142433e7f689de77cc2bc86f1/CHANGELOG.md, says only "Bug fixes and reliability improvements" for 2.1.356. Since that says nothing of a seat, the plain sentences in the two programs' strings were compared as well: none differs by more than a word, or by which strings stand side by side. What changed in the program's code is not known. The documentation, read the same day and not versioned, at the same seven pages, leaves out the same names as at the move before, so none is newly documented. The words "No conversation found to continue" are in both releases' programs, once each.

The check against a fake model server (`tests/pinned_claude.rs`), run on 2.1.356 as `scripts/check-clients claude --no-record` on 2026-12-22, with the profile still asking for `opus`, passed, its full-paths control again listing folders of the owner's home. Its requests were set beside those kept from 2.1.355's check of the same day, and those of the session that still asks for a title too: they are the same but for identifiers, scratch folders and the client's version. So a seat's turns ask for `claude-opus-5-6` at high effort, the one-token `quota` request still names Haiku 4.5, with no effort, and the control asked twice for a title, of `claude-opus-5-6` at medium effort. The next live run confirms the subscription route.

The same check, run the same day on 2.1.356 with the model's full name, passed too, and the control that names `claude-opus-5-5` got turns that ask for that one. `scripts/compare-claude-requests 2.1.355 2.1.356` found no difference from the requests kept from 2.1.355 with the full name, nor in those of the session that still asks for a title.

## Codex

### 0.177.0 to 0.177.3, 2026-12-12

The Codex pin moved from 0.177.0 to 0.177.3 on 2026-12-12, before a live run.

Checked: `codex --help`, `codex resume --help` and `codex login --help` at 0.177.3 still offer `--version`, `--profile`, `-C/--cd`, `resume --last` and `login status`, as the table uses them; at rust-v0.177.3 the source still reads every key the profile writes, with the same values (`forced_login_method`, `model_provider`, `approval_policy`, `sandbox_mode`, `web_search`, `project_doc_max_bytes`, `developer_instructions`, `model`, `model_reasoning_effort`, the `[features]` keys `shell_tool`, `unified_exec`, `apps`, `plugins`, `image_generation` and `multi_agent`, `[agents] enabled`, and each tool server's `command`, `args`, `env`, `required`, `startup_timeout_sec`, `tool_timeout_sec`, `default_tools_approval_mode` and `enabled_tools`); and rust-v0.177.0...rust-v0.177.3 changes no CLI, configuration, feature, tool or MCP source, only the model catalog (GPT-6.3 Astra added; `gpt-6.2-sol` keeps its levels), streaming, context estimates, audio and release builds.

The first live run confirms it.

### The isolation probe of 2026-12-12, at 0.177.3

The live isolation probe of 2026-12-12 ([#14](https://github.com/joeloverbeck/campaign-unfolded/issues/14)) found that profile left the Codex seat's model in code mode: one JavaScript `exec` tool with `view_image`, `apply_patch` and the MCP resource tools inside it, `wait`, `clock.sleep` and the async user-message tools beside it, and the client's own `codex_tui` thread tools; and a held `wait_for_event` polled by a model turn about every 10 s.

Read in openai/codex at rust-v0.177.3:

- `core/src/tools/mod.rs` (`requested_tool_mode`: the model catalog's `tool_mode` overrides the `code_mode` features, and `gpt-6.2-sol` ships `code_mode_only` in `models-manager/models.json`);
- `model-provider/src/provider.rs` (a configured `model_catalog_json` makes a static catalog that no refresh replaces, for the OpenAI provider too);
- `core/src/tools/spec_plan.rs` (`apply_patch` comes from the catalog's `apply_patch_tool_type`, `clock`, `request_user_input_async` and `send_message_to_user_async` from its `experimental_supported_tools`, tool search, which hides tool servers' tools behind it, from `supports_search_tool`; `view_image`, `sleep_tool`, `goals` and `shell_snapshot` are features; `request_user_input` is `[tools.experimental_request_user_input]`; the MCP resource tools come with any tool server);
- and `tui/src/dynamic_tools_mcp.rs`, `app_server_session.rs` and `dynamic_tools.rs` (the interactive client always adds its `codex_tui` thread tools: as a tool server of all thirteen, or, when a configured server already has that name, as six deferred ones, `list_threads`, `list_archived_threads`, `read_thread`, `wait_threads`, `set_thread_title` and `set_thread_archived`; no setting removes them).

`codex debug models --bundled` prints the catalog the program ships. The opt-in check `table/tests/codex_live.rs` runs the pinned Codex with this profile against a stand-in model and records what each request offers.

### The re-probe of 2026-12-12, at 0.177.3

The Codex re-probe of 2026-12-12 found 0.177.3 warning at startup that `[features].multi_agent` is deprecated. At rust-v0.177.3 its feature is `Stage::Deprecated`, and `codex-rs/config/src/loader/mod.rs` warns whenever the user's configuration sets it; `Config::multi_agent_version_override` in `codex-rs/core/src/config/mod.rs` disables subagent tools whenever `[agents] enabled` is false, whatever the model selects, unless `[features] multi_agent_v2` is on (off by default). The profile therefore sets `multi_agent_v2 = false` in its place and keeps `[agents] enabled = false`; the live check fails on any deprecation warning.

### 0.177.3 to 0.177.4, 2026-12-13

The Codex pin moved from 0.177.3 to 0.177.4 on 2026-12-13. Checked: `openai/codex` `rust-v0.177.3...rust-v0.177.4` has two commits (`3700437` composer-prediction access-program fix and `50c90d2` version bump), with zero CLI, configuration, feature, tool, model-catalog or MCP changes; `codex --help`, `codex resume --help`, `codex login --help` and `codex debug models --bundled` on the installed 0.177.4 match 0.177.3; and `scripts/check-clients codex` passes against 0.177.4. The next live run confirms the subscription route.

### Ancestor project roots and skills, read at 0.177.4

Ancestor project-root and skill discovery, read in `openai/codex` at `rust-v0.177.4`: `codex-rs/config/src/project_root_markers.rs` and `codex-rs/config/src/loader/mod.rs` (`discover_project_root`) walk ancestors above `cwd` looking for `[".git"]` by default, loading ancestor `.codex/config.toml` and triggering repository discovery if the owner's home or store sits under a Git directory; `codex-rs/ext/skills/src/host_roots.rs` (`find_project_root` and `repo_agents_skill_roots`) scans `.agents/skills` up to the discovered project root; and `codex-rs/config/src/skills_config.rs` (`SkillsConfig`) and `codex-rs/config/src/config_toml.rs` default `[skills] include_instructions` and `[skills.bundled] enabled` to true.

The base configuration therefore sets `project_root_markers = []`, `[skills] include_instructions = false`, and `[skills.bundled] enabled = false`.

`table/tests/codex_live.rs` verifies this against the pinned Codex with an ancestor `.git/HEAD`, `.codex/config.toml`, and `.agents/skills/owner-bait/SKILL.md` planted in the stand-in owner's home, together with a built-in negative control that strips those three settings and confirms Codex opens ancestor `.codex/config.toml`, scans `.agents/skills`, and injects `<skills_instructions>` naming `owner-bait` into model requests.

### Folder trust on startup, read at 0.177.4

Folder trust on startup, read in `openai/codex` at `rust-v0.177.4`: even with `project_root_markers = []`, `codex-rs/tui/src/config_update.rs` (`read_remote_project_trust`) still checks `default_project_root_markers()` (`[".git"]`) when deciding whether `cwd` is projectless, and blocks startup on the interactive folder trust prompt whenever an ancestor holds `.git/HEAD` unless `cwd` has `[projects.<folder>] trust_level = "trusted"`.

`codex-rs/config/src/loader/mod.rs` (`normalized_project_trust_keys` / `project_trust_key`) looks up the canonicalized path first (and solely, once `cwd` is canonicalized on Linux), so each seat's profile marks its canonicalized table-created folder trusted, matching Claude Code's `hasTrustDialogAccepted`.

That does not widen permissions or load ancestor configuration: `sandbox_mode = "read-only"` (`config_toml.rs` `derive_permission_profile`) and `approval_policy = "never"` (`core/src/config/mod.rs`) remain explicit, and `project_root_markers = []` keeps project-layer discovery scoped to the seat's own folder alone (which has no `.codex`).

### 0.177.4 to 0.179.0, 2026-12-21

The Codex pin moved from 0.177.4 to 0.179.0 on 2026-12-21 ([#145](https://github.com/joeloverbeck/campaign-unfolded/issues/145)). `rust-v0.177.4...rust-v0.179.0` (`50c90d2e92...def35dcf1e`) has 390 commits. The installed releases, compared directly, print the same `codex --help`, `codex resume --help`, `codex login --help` and `codex debug models --bundled`, byte for byte. Their sources at both tags, and the two releases run with a seat's own profile and no `-c` override against a stand-in of every host they asked, give each group of changes this effect on a seat:

- *The background server* (`5c28256138`, `2dd6f1db54`, `d6c8ee3f93`): none. `tui/src/daemon_startup.rs` (`exclusion`) keeps a client started with `--profile`, as every seat is, fresh or resumed, from starting or joining one, at both tags; the first two commits act only on a client that joined one, the third only in `codex update`. Run so, each release was one process that left none behind after Ctrl-C twice. The control, 0.179.0 with the same settings but no `--profile`, started an `app-server --managed-daemon` and its updater from the seat's home, which outlived the client and served its resume.

  No repeatable check guards this: every session of the live check passes `-c` to reach its stand-in model, and such an override keeps a client off the server by itself (`config_exclusion`). So it rests on the source and that one measurement.

- *Memories and skills*: none. Importing another agent's memories (`f78fa6077c`, now on) starts only when someone types `/import`, and looks under `HOME`, the seat's own folder.

  `skills.list` and `skills.read` (`78b91c3706`, `02ba0a4ee4`, `bb50a756cc`) are offered with cloud skills, selected skill roots or an executor's own discovery of skills, none of which a seat has. Since `fb4cfc8f37` they are also offered for any enabled host skill while `host_skills_read` or `pathless_host_skills` is on, both off by default (`ext/skills/src/preparation.rs`, `core/src/session/mod.rs`). In a seat, `[skills] include_instructions = false` empties the catalog of host skills, which shuts that gate whatever those two say: with a skill in its home and `host_skills_read` on, 0.179.0 offered both tools without that setting and neither with it, on 2026-12-21.

  At both releases a seat was offered the stand-in server's one tool and the three MCP resource tools alone, and the live check fails on any tool beyond a seat's own and those three.

- *Resuming and permissions*: none. `resume --last` continues the newest conversation of the home and starts a fresh one where there is none (`tui/src/lib.rs`); `0d05c71b67` changes the picker inside the client alone. The server now settles a new thread's permissions (`06a7dda18f`, `0f1e5ff669`), from the same configuration; a resumed thread's are its saved ones or the configuration's, which are the same in a seat. Every turn, launched and resumed, was recorded with `never`, `read-only`, `gpt-6.2-sol` and `high`, as at 0.177.4.

Outside those groups, one change reached a seat's window. `tui_multi_backend` is on by default since `32734e51a9`: a client signed in with ChatGPT adds the account's Codex Cloud tasks to the list that `/agents` opens, where whoever sits at the window could open one. The model's thread tools stay on the local conversations (`tui/src/app/app_server_events.rs`). Run so, 0.179.0 asked `codex-cloud-backend.chatgpt.com` once the list was open and 0.177.4 did not, so the profile sets `tui_multi_backend = false`; the live check opens the list and has a control without the setting.

Two more changes need none: the client now closes its tool server's input as it sends `SIGTERM`, and kills it 2 seconds later (`142cc38efc`), and `campaign-seat` still leaves its seat (`tests/running.rs`); and the year's recap (`4c4bec5c32`) is offered only to a session started with no prompt, never to a seat's.

The sources named above for tools, ancestor discovery, folder trust and the shared sign-in still read as described there. The source at `rust-v0.179.0` still reads every key the profile writes, with the same values: the keys and their types are unchanged between the tags (`config/src/config_toml.rs`, `types.rs`, `mcp_types.rs` and `skills_config.rs`), each is still used, and every `[features]` key but `tui_multi_backend` keeps its stage and its default.

The client also calls the model by itself, on the plan's quota, in short-lived threads without tools that the table never sees. Two such calls come near a seat, both as at 0.177.4:

- *The title.* The first prompt of a conversation that has no name is sent for a title (`tui/src/app/thread_routing.rs`, `handle_active_thread_event`), and no setting stops it: one call for each fresh conversation, none for a resumed one, as in the requests kept from the live check of 2026-12-21. It goes to `gpt-5.6-luna` at low effort only where the client's catalog lists that model (`tui/src/app/thread_title.rs`). A seat's catalog lists the seat's model alone, so the title is asked of that, at the profile's effort. The live check showed `gpt-6.2-sol` at `high`, but it replaces the provider, which by itself rules `gpt-5.6-luna` out; on the subscription route, the model rests on the source.
- *The recap* (`tui/src/app/recap.rs`). The client asks for a recap of the conversation once it has three completed turns, a resumed conversation's earlier ones among them, and 30 minutes have passed since the later of its terminal losing focus and its last turn's end, unless a turn is running, as one is during a held wait. It goes to the seat's model at the profile's effort. `[tui] auto_recap = false` stops it. The profile does not set that: its control in the live check would have to wait the 30 minutes.

  A client takes its terminal to have focus until told otherwise (`tui/src/tui.rs`). The table's tmux servers read no configuration, and tmux 3.6 leaves `focus-events` off, so they ask the owner's terminal for no focus reports. Yet when the owner detaches with Ctrl-b d, as the table says to, tmux itself reports lost focus to the window on show, if that window was also on show when they attached. Measured on 2026-12-21, going to another window, detaching from one and closing the terminal reported nothing. So a seat can make the call in the table's own windows after such a detach, and not in one nobody attached to; a seat started by hand can in any terminal that reports focus.

  Three sessions of 0.179.0 with a seat's profile showed the first two that day, against a stand-in model, in tmux servers started as the table's are: after three turns, the one attached to and detached from asked for a recap 30 minutes later, and neither the one never attached to nor one detached from with `auto_recap = false` did in 32.

`scripts/check-clients codex --no-record` passed on 0.179.0 on 2026-12-21, its paused runs showing the words the README records for a usage limit and a refused sign-in. The next live run confirms the subscription route.

### The recap turned off, the title's model and the startup warning, 0.179.0, 2026-12-21

*The recap* is off since [#149](https://github.com/joeloverbeck/campaign-unfolded/issues/149): the profile sets `[tui] auto_recap = false`. `CAMPAIGN_CODEX_LIVE=recap` runs the part of `tests/codex_live.rs` that shows it, against a stand-in model. It gives two seats three turns each, attaches to each one's window, leaves it with Ctrl-b d and waits 32 minutes. On 2026-12-21:

- the seat as launched asked for no recap, and the control without the setting asked for one 30.0 minutes after its window was left;
- with the profile as it was before the setting, the check failed twice over: the seat as launched asked after 30.0 minutes, and the control had no setting to go without;
- with a control that kept the setting, the check failed, since the control asked for none.

The requests went to `gpt-6.2-sol` at `high`. The stand-in's answer was no recap, and the client asked once more 30 seconds later. By the source, `/recap` typed into the window still asks for one (`tui/src/app/recap.rs`, `recap_trigger_enabled`).

*The title* goes to `gpt-6.2-sol` at `high` on the subscription route too: the [live run of #117](https://github.com/joeloverbeck/campaign-unfolded/issues/117#issuecomment-7913954319) saw one such call, at the fresh start only. That no longer rests on the source.

*The startup warning.* A Codex seat's status line shows `⚠ 1 warning`. Opened with F2 in the sessions of the live check of 2026-12-21, it was one of one: `Running without the shared background server: --profile requires embedded mode.` It is the background server of the record above, kept off by the seat's own `--profile`. #117's report took the cause to be the log line `TUI task delegation is unavailable without its MCP server`. The same session logged that line, but no warning shows it.

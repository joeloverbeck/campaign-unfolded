# What each client does at a seat

What Claude Code and Codex do at a usage limit, add to a session or call by themselves when they play a seat, and how the seats' homes are signed in. Findings keep the version and date they were recorded with. The launcher and the launch profiles that this page speaks of are [`unfolded-client-launch`](https://github.com/joeloverbeck/unfolded-tabletop/blob/1b5e923fa74587fdffceccd0297510ca7f36f001/client-launch/src/lib.rs)'s, which came from this table; [what stays here](agents/clients.md) is each client's version, model and effort, the seats' parts and tools, and the checks. To start a seat, see the README's [Play a seat with Claude Code or Codex](../README.md#play-a-seat-with-claude-code-or-codex).

## At a usage limit or after a lost sign-in

Once a session runs, the table cannot see its client's usage limit or sign-in, only the session's tool calls. When a client stops at a usage limit or loses its sign-in, those calls stop and the table changes nothing: the seat's decision stays open, and no other session takes the seat.

Nothing can switch to a paid route: the session has no API key or billing variable in its environment, the seats' home allows only a subscription sign-in, and you confirmed that charges past the plan are off.

The client's own message about the limit shows in its terminal. When the client ends, the console tells only you that the seat's session has ended, that nothing switched to a paid route if it stopped at a usage limit, that after a lost sign-in you sign the seats' home in again with the command it shows, and the commands to go on with the same session, once the limit resets or once you have signed in, or to start a fresh one. A client still open at its limit keeps the seat; go on in it once the limit resets, or close it.

While the seats' home is signed out, the launcher refuses and shows the sign-in command. Its check cannot see a sign-in the provider has expired or revoked, as the console's note says: it reads only what this machine keeps. On 2026-12-12, with every connection beyond this machine refused, `claude auth status` reported `loggedIn: true` for a token no server had ever accepted, and `codex login status` reported `Logged in using ChatGPT` for a stand-in sign-in without connecting anywhere. The launcher then starts the session, and the client stops at its first turn as it does after a lost sign-in.

### How the checks show it

`scripts/check-clients` shows this with each pinned client against its stand-in model, as a PC seat started by the launcher at a running table. The seat's turn returns `get_context`'s open decision to the model, and the stand-in answers the next request with the provider's usage limit, and in a second run with a refused sign-in.

For Claude Code that is a 429 with the subscription's rate-limit headers, rejected for the five-hour window with extra usage off, or a 401 for an expired token followed by a refused refresh: its sign-in server's `invalid_grant`, which the stand-in answers through a TLS front only the session trusts. For Codex it is the `usage_limit_reached` 429, or a 401 followed by a refused refresh of the ChatGPT sign-in.

Each run shows that the decision, its options and the history are unchanged once the client has ended, and that the session kept the seat while it stayed open. It shows that no other seat or controller changed and that no second session started. It watches the open client for 15 seconds after the stop and fails if the client calls the model again later than 5 seconds after it, and if `--waits` shows the paused seat any idle call.

The session's environment had none of the owner's API keys, billing variables or displays, and the seats' home holds no API key. The client reached only the stand-in, with the subscription's sign-in: every other connection it tried, through a proxy that refuses them all, is listed in the check's output, and `strace` saw none leave the machine. The console said the session ended, that nothing switched to a paid route, gave the seats' home's sign-in command and gave `--resume`.

### What each client showed

What each client showed in those runs, on 2026-12-12:

- Claude Code at the limit: `You've hit your 5-hour limit · resets 4:30pm`, then `Usage limit reached · set to continue automatically at 4:30pm` and `Continuing automatically at 4:30pm · esc to cancel · /usage-credits to continue now`. After a Ctrl-C it also offered `/upgrade or /usage-credits to finish what you're working on`. It retries by itself when the limit resets; the first Ctrl-C cancels that.
- Claude Code with a refused sign-in: `Login expired · Please run /login`, then `Once fixed, resend your message` (`Once fixed, send a message` in 2.1.353, on 2026-12-21), once its sign-in server refused the refresh of the token with `invalid_grant`. It asked for the refresh once. Before the stand-in answered the refresh, when the proxy refused it, the client showed `Please run /login · API Error: 401 OAuth token has expired.` instead.
- Codex at the limit: `You've hit your usage limit. Upgrade to Pro (https://chatgpt.com/explore/pro), visit https://chatgpt.com/settings/usage to purchase more credits or try again at 4:35 PM.`
- Codex with a refused sign-in: `Your access token could not be refreshed because your refresh token has expired. Please log out and sign in again.` It sent the refused turn once more, 0.06 seconds after the first, before it asked for the refresh.
- After the stop, while each client stayed open for 15 seconds, neither called the model again, apart from that one resend of Codex's, and `--waits` showed the paused seat no idle call. Claude Code's own retry at the limit's reset, an hour after the stop in these runs, lies beyond them.

### Each client's paid offer

Each client names a paid way on, as `/usage-credits`, `/upgrade` or buying credits. Neither client took one in these runs.

### What is unverified about limits and sign-ins

Still unverified: the real providers' limit and sign-in answers. The stand-ins follow the shapes each pinned client reads, but no live run has reached a limit or lost a sign-in, so the providers' wording and headers, and whether either client then shows something else, are unknown.

The Claude Code stand-in's 429 carries `anthropic-ratelimit-unified-*` headers whose names appear in the 2.1.346 program, and the client showed the 5-hour limit and its reset; which of those headers it reads was not traced. Its refused refresh is the standard OAuth `invalid_grant` answer, not one seen from Anthropic's sign-in server. The checks also stand in for the services the subscription route uses besides the model, such as Codex's account check.

## The versions the table admits

The table admits Claude Code 2.1.358 and codex-cli 0.180.0 alone: the versions its launch profiles were written and checked with, pinned with each profile's model and effort in `GAME` (`table/src/admission.rs`). The Claude Code profile names its model in full, `claude-opus-5-6`, at high effort, as the owner [chose](https://github.com/joeloverbeck/campaign-unfolded/issues/105#issuecomment-7952060200) on 2026-12-22.

Until that day the profile asked for the alias `opus`, which does not hold a seat to one Opus:

- *Between releases.* 2.1.353 asked the fake model server for Opus 5.5 and 2.1.354 for Opus 5.6, on 2026-12-21, and 2.1.355 and 2.1.356 for Opus 5.6 on 2026-12-22. 2.1.358, given the full name, asked for that model on 2026-12-27.
- *Within one release, on the subscription.* In the sitting of [#118](https://github.com/joeloverbeck/campaign-unfolded/issues/118) on 2026-12-22, two seats on 2.1.355 started about a second apart by the same profile. One played on Opus 5.6. The other asked for `claude-opus-5-5` and got it for all of its 27 replies before the break. The cause inside the client is not known: the [model configuration page](https://code.claude.com/docs/en/model-config) gives cases in which an alias means an earlier version, and none of them fits.

That page says to use the full name to pin a version. The first two live runs on the full name, of 2026-12-27 ([#222](https://github.com/joeloverbeck/campaign-unfolded/issues/222)) on 2.1.358, held to it: by the client's own records, all 55 replies of their three Claude Code seats came from `claude-opus-5-6` at high effort, and their totals name no other model.

A resumed Claude Code seat plays on the model its start asks for, not on the one its conversation was saved with: 2.1.355, resumed with `--model claude-opus-5-5` after a session on Opus 5.6, asked the fake model server for Opus 5.5 on 2026-12-22. The sitting of that day showed the same on the subscription: when the owner came back and both seats were started again, both asked for `claude-opus-5-6`, the one that had begun on Opus 5.5 among them. The fake-server check fails if a seat, fresh or resumed, asks for another model or effort than the check names.

Given `--mcp-config` or `--append-system-prompt-file` with a full path and another argument after it, every release of Claude Code checked since 2.1.347 lists every folder from `/` down to that file's, your home included, so a seat's session names both files from its own folder. The check against a fake model server found this under `strace` on 2026-12-15.

Each pin's next live run confirms its subscription route. The launcher and `scripts/check-clients` refuse any other version and say to move the pin to it, by the steps in [Moving a pin](agents/clients.md#moving-a-pin), which include a live check of the new version with its launch profile.

A confirmation of no charges past the plan holds for the version it was recorded for, and none is recorded for a version the table does not admit.

Before each live run, run `scripts/check-clients`. For Claude Code it runs the [check of the pinned client against a fake model server](runbooks/pinned-claude-check.md), which shows the seat's tools alone reach the model, the client calls the model no more once a turn has ended, and it reads nothing of your home; a move of the Claude Code pin runs it on the new version.

Before adding a flag, setting or environment variable to either launch profile, check it against the [client sources](agents/clients.md).

## Why a Claude Code seat starts idle

Claude Code sends a prompt given at launch before the seat's tool server has connected, so that turn offers the model no tools. Measured on 2026-12-12 with 2.1.346 against a fake model server: neither `MCP_CONNECTION_NONBLOCKING=0`, `alwaysLoad`, `CLAUDE_CODE_MCP_STARTUP_WAIT_MS` nor naming the server's tools makes it wait. So a Claude Code session opens with no prompt, and you type it.

Every later turn offers the seat's tools, with a placeholder of the client's own unless tool search is off, as the profile has it. `--tools ""`, `--permission-mode dontAsk` with the `mcp__campaign-seat` rule, `--strict-mcp-config` and `--disable-slash-commands` remove none of the seat's tools.

## What Claude Code adds on your subscription

On your subscription, Claude Code 2.1.346 offers a seat's model more than the seat's tools, and tells it who you are. The [live probe of 2026-12-12](https://github.com/joeloverbeck/campaign-unfolded/issues/13#issuecomment-7651339050) found both. The check against a fake model server signs the seats' home in as a made-up subscription, so it sees what the client adds of its own; what the API adds, and what your own account holds, only a live run shows.

### `EndConversation`

The client adds its own `EndConversation` tool to every turn that offers any tool, when a feature flag its subscription route serves is on: `tengu_umber_kestrel`, found by switching the cached flags of a seats' home on and off against a fake server.

Nothing in 2.1.346 removes it. `--tools ""`, `--disallowedTools EndConversation`, a `permissions.deny` rule in the seats' settings, replacing the system prompt and the client's own flag overrides all left it in place against a fake server signed in as a subscription, and the [live run of 2026-12-12](https://github.com/joeloverbeck/campaign-unfolded/issues/13#issuecomment-7651826623) saw it despite `--disallowedTools`. No environment variable names it.

The table does not edit the client's cached flags, which the client refreshes from its server. Treat it as a tool every Claude Code seat is offered. The fake-server check fails if the client offers any other tool besides the seat's.

### The advisor

The API adds its deferred `advisor` tool. The profile turns it off with `CLAUDE_CODE_DISABLE_ADVISOR_TOOL=1`, the switch Claude Code's changelog gives, and the live run of 2026-12-12 confirmed it gone.

### Prompt suggestions

After each turn, Claude Code asks the session's model, with the session's conversation, for the line you might type next, and shows it dimmed in the seat's window. A feature flag its subscription route serves, `tengu_chomp_inflection`, turns this on, and the [live run of 2026-12-13](https://github.com/joeloverbeck/campaign-unfolded/issues/16#issuecomment-7678963251) saw such lines in seat windows. Each is a model call the table never sees.

The profile turns them off with `CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION=false`, which Claude Code's documentation gives and ranks above the `promptSuggestionEnabled` setting; the documentation names no other effect of `false`.

The fake-server check holds that flag in its seats' home and fails if a session, fresh or resumed, calls the model again once its turn has ended.

Only a live run in which a seat ends a turn and stays open can show that none comes on your subscription. In [that of 2026-12-21](https://github.com/joeloverbeck/campaign-unfolded/issues/117#issuecomment-7913954319), each seat's one finished turn ended about two seconds before its client was closed.

### A name for each session, and a quota request

Claude Code asks a model to name each session: a call beside the seat's turns, on your plan's quota, that offers no tools and never reaches the table. The profile turns it off with `CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1`.

Claude Code's documentation says that the variable skips this request, and names two other effects: the client no longer sets the terminal's title, nor reports its status there. The table uses neither.

The fake-server check fails if a session, fresh or resumed, asks for a name. Every release checked since 2.1.353 asked for none with the variable, and on 2.1.353 the seat's turns were the same as without it.

Without the variable, the call goes to the seat's own model at medium effort against the fake model server. On your subscription it very likely went to Haiku 5.5, not the seat's model: the documentation names a Haiku-class model, and in the [live run of 2026-12-21](https://github.com/joeloverbeck/campaign-unfolded/issues/117#issuecomment-7913954319) the client's own totals showed the same small Haiku amount in each of its two conversations. Nobody has seen that request itself. [#152](https://github.com/joeloverbeck/campaign-unfolded/issues/152) holds the evidence.

The sitting of 2026-12-22 ([#118](https://github.com/joeloverbeck/campaign-unfolded/issues/118)), on 2.1.355, was the first live run with the variable. The client's own records of it show no name asked for: neither of its two Claude Code conversations kept an `ai-title` row, and neither's totals name a Haiku model. The same holds for the three Claude Code seats of 2026-12-27, on 2.1.358. The seven earlier seat conversations kept on the subscription, of 2.1.346 to 2.1.353, each have such rows, and Haiku 5.5 in their totals. No request was watched on its way out.

Before a session's first turn, the client also sends a one-token `quota` request. Against the fake model server, every release checked since 2.1.353 named Haiku 4.5 for it. The totals of the live runs of 2026-12-21, 2026-12-22 and 2026-12-27 name no Haiku 4.5, so whether the request goes out on the subscription is unknown.

The fake-server check fails on any request to the model but a seat's turn and this one, and shows it.

### Two things a seat's window can do

These were read in the changelog of 2.1.354 and in the documentation, both on 2026-12-21, and not tried.

- Shift+Up and Shift+Down set the effort, and a level picked in the session outranks the profile's `--effort`. A stray key in a seat's own window could move the seat off high effort.
- A seat you start by hand in Ghostty or Kitty may show the start of Claude's reply in a desktop notification. The setting `showNotificationPreviews` turns that off, and the profile does not set it. None leaves the table's own tmux windows.

### Your email address

Each Claude Code session tells its model your account's email address, from the sign-in's cached profile in the seats' home, with an instruction to keep it private. No flag, setting or environment variable of 2.1.346 removes it: `IS_DEMO`, `CLAUDE_CODE_USER_EMAIL` and turning attachments off left it in place against a fake server signed in as a subscription. The table does not change the client's sign-in state to hide it. Treat the address as known to every Claude Code seat.

The probe also found your organization's identifier recorded in the session's transcript; that record carries no text for the model, and a fake server signed in as a subscription received no organization identifier, so only a live run's requests could show it reaching the model.

### Your desktop, your runtime folder and other sessions

Each seat's sessions get a runtime folder of their own instead of yours under `/run/user`: `/tmp/seat-` and a short name made from the seat's folder, that only you can open. The launcher refuses a folder of that name that someone else could open.

It runs the client as its child and removes the folder when the client ends or cannot be started, unless another session of the same seat, started by another launcher, still runs in it; a launcher killed outright leaves its folder for the system to clear from `/tmp`. A session that starts while the seat's last one is removing the folder waits for the removal, then is refused with `start again`; it never runs in a folder being removed.

Claude Code keeps its socket for messaging other sessions in `$XDG_RUNTIME_DIR/cc-socks`, but when that socket's path would be longer than a socket path may be, about 104 bytes, it keeps it in the shared `/tmp/cc-socks-UID` beside every other session's. A seat's folder is deep enough for that, as the live run of 2026-12-12 found, so the runtime folder is not the seat's folder. The launcher refuses to start a Claude Code session whose runtime folder would still be too deep for that socket; Codex keeps no such socket, so a Codex seat is not refused for it.

The session bus address names a socket in the runtime folder that nothing listens on, so neither the client nor what it runs, such as `xdg-mime` calling `dbus-send`, is pointed at your desktop's D-Bus session bus. Sessions inherit neither `DISPLAY` nor `WAYLAND_DISPLAY`: Claude Code's setup of its URL handler ran `xprop`, which connected to the owner's X display in the live run of 2026-12-12.

All this is enforced only as far as the environment goes: with no sandbox, a process the client starts could still open your bus or runtime folder by its path.

The fake-server check gives its stand-in owner a runtime folder with a listening session bus and messaging socket, and a seat's folder as deep as a live run's. Its owner's environment names a display. It fails if the client touches that runtime folder or connects to either socket, connects to an X11 or Wayland display's socket, touches anything in `/tmp/cc-socks-*`, or keeps its messaging socket outside its own runtime folder.

### Messages from other sessions

The seats' settings set `crossSessionInbound` to `refuse`, a value 2.1.346 accepts, but no check has shown that a seat turns another session's message away.

## Model calls Codex makes by itself

Codex 0.180.0 also calls the model by itself, beside a seat's turns. Each call goes to the seat's model on your plan's quota, offers it no tools, and never reaches the table, so a sitting's report does not count it.

### A title for each conversation

As a fresh Codex conversation starts, the client sends its first prompt to the model again and asks for a title: one call for each `--launch`, none for a `--resume` that brings a conversation back. No setting stops it.

Codex would ask the smaller `gpt-5.6-luna`, but a seat's catalog lists the seat's model alone, so by Codex's source the call goes to `gpt-6.2-sol` at `high`. The stand-in check sees the call, and the [live run of 2026-12-21](https://github.com/joeloverbeck/campaign-unfolded/issues/117#issuecomment-7913954319) showed that model and effort on the subscription.

### A recap while you are away

The seats' profile turns this call off, with `auto_recap = false` under `[tui]`. By Codex's source, `/recap` typed into a seat's window would still ask for one.

Left on, Codex asks for a recap of the conversation once it has three completed turns and 30 minutes have passed since its terminal lost focus and its last turn ended, unless a turn is running, as one is while a seat holds its wait. In the table's own tmux windows, detaching with Ctrl-b d counts as losing focus for the window on show, if it was also on show when you attached. A seat you start by hand loses it in any terminal that reports focus.

On 2026-12-21, Codex 0.179.0 was run at two seats against a stand-in model, and each one's window was left with Ctrl-b d after three turns. The seat as launched asked for no recap in 32 minutes, and a control without the setting asked for one after 30. The check takes half an hour, so it runs only when it is [named](#checking-the-codex-profile).

## What a Codex seat can use and reach

### A Codex seat's tools

A Codex seat calls its tools directly, so a held wait costs no model turn and the profile's 24-hour tool timeout applies.

Codex 0.180.0 would otherwise run `gpt-6.2-sol`'s tools through code mode, a JavaScript runner that could read local files and that polls a held wait with a model turn about every 10 seconds. The model's own catalog decides that, not a setting, so the launcher writes each Codex seat's home a catalog of that model alone, taken from `codex debug models --bundled` with code mode, the patch tool, tool search and the model's extra tools turned off.

Each home's configuration also turns off `view_image`, the sleep, goal and user-question tools, the shell snapshot, bundled skills, skill instructions, and ancestor project-root discovery (`project_root_markers = []`), so a `.git` directory in your home or above `--store` does not pull ancestor `.codex/config.toml` or `.agents/skills` into a seat.

`scripts/check-clients codex` checks this on the pinned version under `strace` and against model requests with an ancestor `.git/HEAD`, `.codex/config.toml` and `.agents/skills/owner-bait/SKILL.md` planted in the stand-in owner's home.

Each seat's profile marks its canonicalized table-created folder trusted so Codex does not pause at its folder-trust prompt under an ancestor Git directory, while keeping `sandbox_mode = "read-only"` and `approval_policy = "never"` explicit.

Machine-wide Codex requirements, which could name another catalog or switch tools back on, are refused.

### A Codex seat's thread tools and home

The interactive client always gives the model its own thread tools, which no setting removes at 0.180.0. The profile narrows them to six hidden ones, among them `list_threads` and `read_thread`, which list and read every conversation in the session's Codex home. So each Codex seat plays from a home of its own, one per table and seat, under `clients/codex/seats/` beside the table, and no Codex seat reaches another seat's conversation.

### Codex's task list

Since 0.179.0 the task list that `/agents` opens in a Codex window also holds your account's Codex Cloud tasks unless a setting turns that off. No tool reaches them, but whoever sits at the window could open one there, so each home sets `tui_multi_backend = false`; `scripts/check-clients codex` opens the list and fails if the window asks the Cloud's host.

### The warning in a Codex seat's status line

A Codex seat's window shows `⚠ 1 warning` in its status line, as in the [live run of 2026-12-21](https://github.com/joeloverbeck/campaign-unfolded/issues/117#issuecomment-7913954319) with 0.179.0. Opened with F2 in that day's stand-in check, of a PC's seat and a GM's, it read `Running without the shared background server: --profile requires embedded mode.` That is as intended: each seat starts with a profile of its own, and so runs no server that other sessions could join. A second warning, or another text, is news: `scripts/check-clients codex` fails on one in its own sessions, and one in a live run is a finding.

### A Codex seat's home across hand-overs

A seat keeps its home across hand-overs, so that `codex resume --last` finds its conversation. A later Codex controller of the same seat can therefore read an earlier Codex controller's conversation of that seat: the same character's view, with what the earlier session said and was told. Nothing of another seat is there. Hand the seat to Claude Code or the stand-in in between and the next Codex controller still finds the last Codex conversation.

### The one sign-in every Codex seat shares

Every Codex seat's home is signed in by your one sign-in: its `auth.json` is a link to `clients/codex/auth.json`, the one `CODEX_HOME=… codex login` writes, kept readable by you alone. Codex 0.180.0 reads its sign-in through the link, saves a refreshed token onto the link's target, so the link stays, and commits a refresh under a lock beside that target after checking that the stored sign-in did not change meanwhile. Sessions in separate homes share a refresh as sessions in one home do.

The seats' homes keep credentials in that file, never the system keyring, whose entries Codex keys by the home's path. `--readiness` refuses a seat's home whose `auth.json` is anything other than that link, and `--inspect` names the seat's Codex home.

## The home every Claude Code seat shares

Every Claude Code seat at every table plays from one home, `clients/claude/` beside the table, signed in once.

### Transcripts

Each session keeps its transcripts in that home's `projects/` folder, under its own seat folder's name, and `--continue` finds them there. Only the seat's tool list keeps a session from the other seats' transcripts: the live check of 2026-12-12 saw a GM's client list every Claude Code seat's transcript folder, other tables' included, in Claude Code's own retention sweep, which deletes transcripts older than `cleanupPeriodDays`, 30 days by default.

The seats' settings set `cleanupPeriodDays` to 36500 days, since 2.1.346 refuses 0, so that a sweep deletes no transcript younger than a century. No check shows that the sweep honours it: the fake-server check could not make 2.1.346 sweep at all, even with a one-day period and a 400-day-old transcript over a seven-minute session on 2026-12-12, so it shows only that the session neither deleted nor opened another seat's transcript.

The fake-server check fails if the seat's session writes no transcript, or if the launcher's `--resume`, which starts the client with `--continue`, does not bring back that conversation.

### Why the seats share one sign-in

Homes of their own, as Codex seats have, cannot share your one Claude sign-in. Measured on 2026-12-12 against a stand-in sign-in server that, like an OAuth server rotating refresh tokens, issues a new refresh token at each refresh and refuses the old one: with a copy of the sign-in in each of two homes, the second home's refresh was refused with `invalid_grant` and Claude Code cleared its tokens there.

With both homes' `.credentials.json` as links to one file, as Codex seats' `auth.json` are, Claude Code 2.1.346 replaced the link with a file of its own at its first refresh, and the other home, still linked to the old sign-in, was refused and cleared the same way. Its refresh lock is per home.

Claude Code's changelog treats a refreshed token as spent: an exit before a slow refresh was saved "could sign you out". So a home per Claude Code seat would need a sign-in of its own per seat.

[Your decision of 2026-12-12](https://github.com/joeloverbeck/campaign-unfolded/issues/14#issuecomment-7655640395) keeps one shared home, signed in once, with the settings above, and records a known limitation: a seat's client process can reach the other seats' transcripts in that home, and only its tool list stops it, so the model never sees them.

### One prompt history

The seats also share one prompt history, the home's `history.jsonl`. Claude Code 2.1.346 has no switch that turns off prompt history alone: `CLAUDE_CODE_SKIP_PROMPT_HISTORY`, which the profile set from 2026-12-12, also turns off the session's transcript, so the [overnight run of 2026-12-13](https://github.com/joeloverbeck/campaign-unfolded/issues/15#issuecomment-7666133445) kept no transcript and `--resume` found nothing. The profile no longer sets it.

Each line typed into any seat's window goes to that history with the seat's folder, which names the table and seat, the session's identifier and the time; up-arrow and Ctrl-R in any seat's window can show it. The only line you type into a seat is the launcher's, `Take your seat at the table: call get_context.` or `Return to the table: call get_context.`, which is the same for every seat and says nothing of it. Type nothing else into a seat's window. The fake-server check fails if the history holds any other line.

[Your decision of 2026-12-13](https://github.com/joeloverbeck/campaign-unfolded/issues/17#issuecomment-7678033281) keeps this shared home, with this limitation, for [#17](https://github.com/joeloverbeck/campaign-unfolded/issues/17)'s private rehearsal.

## Checking the Codex profile

To check the Codex profile against the installed client, without reaching OpenAI, run `CAMPAIGN_CODEX_LIVE=1 cargo test -p campaign-table --test codex_live`. It starts the pinned Codex with a PC seat's and then a GM seat's exact profile and environment at one table, each in a tmux session of its own, with only the provider pointed at a stand-in model on 127.0.0.1 and a stand-in seat server that holds `wait_for_event` for a minute.

It records the tools and instructions of every request and counts the requests that arrive while the wait is held. From the GM's session it tries tools that read files or run code, and the thread tools on the PC's conversation. It fails if any tool beyond the seat's own is offered, a forbidden tool answers, or the GM reaches the PC's conversation.

It opens the task list of a seat signed in with a made-up ChatGPT sign-in, behind a proxy that refuses everything, and fails if the window asks for Codex Cloud tasks, or if the proxy sees nothing of the client's sign-in.

It then runs a PC seat and a GM seat through `campaign-seat --launch` at a running table with an ancestor `.git/HEAD`, `.codex/config.toml` and `.agents/skills/owner-bait/SKILL.md` planted in the stand-in owner's home, closes the table and clients, restarts the table from its store, and resumes the GM with `campaign-seat --resume` (`codex resume --last --profile … --cd …`).

It fails unless the launcher names the line to type, the same conversation returns with the seat's tools alone and no forbidden tool, PC conversation, ancestor skill/config read, `<skills_instructions>` or deprecation warning.

It then pauses a PC seat at a usage limit and at a refused sign-in, as described under [usage limits](#at-a-usage-limit-or-after-a-lost-sign-in) above; the resume and pause parts need `strace`, `socat`, `openssl`, `script` and tmux.

`scripts/check-clients codex` took 3 and a half minutes on 2026-12-26 with the tests already built, one of them the GM's held wait. When it passes there is nothing to read; its output in `target/tmp/check-clients/codex.log` holds what each paused run showed.

Run it after any change to the Codex profile and when [the Codex pin moves](agents/clients.md#moving-a-pin); `scripts/check-clients codex` runs it and records it when it passes. CI has no Codex, so there it only says it was skipped.

One part runs only when it is named, because Codex waits 30 minutes before it asks for a recap and no setting shortens that: `CAMPAIGN_CODEX_LIVE=recap cargo test -p campaign-table --test codex_live`. Run it after a change to `auto_recap`, or where a new version changed how Codex asks for recaps (`tui/src/app/recap.rs`).

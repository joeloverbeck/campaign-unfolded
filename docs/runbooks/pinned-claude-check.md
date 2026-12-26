# Check the pinned Claude Code against a fake model server

This check runs the pinned Claude Code with a seat's own launch profile and the real seat server, against a fake model server on 127.0.0.1. It shows what reaches the model and what the client's process opens. It spends no quota and uses none of your sign-ins: a stand-in answers the sign-in check, a made-up subscription sign-in signs the requests, and a proxy that refuses every connection catches anything not sent to the fake server.

| | |
| --- | --- |
| **When** | After the Claude Code pin moves, and before each live probe of the seats. |
| **Needs** | The pinned Claude Code on `PATH`, `strace`, `script` (util-linux), tmux, `socat` and `openssl`. CI has none of them, so the tests are ignored unless asked for. |
| **Burden** | `scripts/check-clients claude` took 23 seconds on 2026-12-26 with the tests already built; its four tests go side by side. When it passes there is nothing to read. Its output, kept in `target/tmp/check-clients/claude.log`, holds what each paused run showed: the client's screen, its model turns after the stop, the console's note and the seat's waits; read it only after a pin move, to bring the [record of what Claude Code shows](../what-clients-do-at-a-seat.md#what-each-client-showed) up to date. |

Before any live run, run it with `scripts/check-clients claude`, which records the check only when it passes; the launcher plays no Claude Code seat until that record matches the installed version and the table's current launch profile. It runs:

```sh
cargo test --locked -p campaign-table --test pinned_claude -- --ignored --nocapture
```

It passes when:

- every turn of the seat's session offers the model the seat's four tools and nothing else but the client's own `EndConversation`, which [nothing removes](../what-clients-do-at-a-seat.md#endconversation);
- every turn asks for the model the profile names, at its effort;
- the system prompt holds the seat's part, and nothing from a file in the owner's home;
- the model's call to `get_context` reaches the seat server, so the permission profile lets the seat's tools run without asking;
- once its turn has ended, the session calls the model no more in the 3 seconds before the check closes it, nor as it closes. The seats' home holds the cached feature flag that turns on Claude Code's prompt suggestions, so a suggestion would show here as a model call with the session's conversation;
- every request to the model is one of the seat's turns or the client's one-token `quota` request, each recognised by what it carries. This holds in every session of the check, those of the free-play and pause runs included. Any other request fails the check, which shows its model, its effort and what it carries.

  The profile turns off the client's request for [a name for each session](../what-clients-do-at-a-seat.md#a-name-for-each-session-and-a-quota-request), so that one fails it too;
- `strace` shows the client's processes touched nothing in the owner's home outside the table's data folder or in the owner's runtime folder, connected to nothing beyond this machine and to no X11 or Wayland display, though the owner's environment names one, touched nothing in `/tmp/cc-socks-*`, and kept the client's messaging socket in the session's own runtime folder.

  Looking at the folders above the data folder, and whether they hold a Git repository, is allowed: finding a path inside the home needs it. Before each session's `HOME` became its seat's folder, Claude Code also listed `~/.claude/skills`, `~/.claude/agents` and the like as project folders above its working folder.

  Given `--mcp-config` or `--append-system-prompt-file` with a full path and another argument after it, Claude Code [lists every folder from `/` down to that file's](../what-clients-do-at-a-seat.md#the-versions-the-table-admits), so the profile names `mcp.json` and `role.md` from the seat's folder, where the session runs;
- another seat's transcript, planted in the seats' shared home 400 days old, is still there, unchanged, and the client never opened it to read or write; looking at it, as a retention sweep may, is allowed. Claude Code's retention sweep does not run in this check, so this does not show that `cleanupPeriodDays` keeps [the transcript](../what-clients-do-at-a-seat.md#transcripts);
- after the client has ended at Ctrl-C twice, the session's transcript is in the seats' home under `projects/`, holding the line the owner typed;
- `campaign-seat --resume`, run as the owner runs it, tells the owner the line to type and that the session closes with Ctrl-C twice, and the session it starts with `--continue` comes up. Its first turn brings the model the first session's conversation with the line typed into it, and it calls the model no more once that turn has ended. Its `strace` log, kept apart as `strace-resumed.log`, passes the same checks of the owner's home, the shared sockets, displays and the other seat's transcript as the first session's, since `--continue` looks through the home's transcripts; its messaging socket is in the runtime folder the launcher made for it in `/tmp`;
- the home's prompt history holds the launcher's two lines, the only lines the check types, and no other. Every seat's typed lines go to [that one history](../what-clients-do-at-a-seat.md#one-prompt-history).

Two more runs pause a seat: the launcher starts Claude Code for a PC seat at a running table, in a tmux window of the check's own, and the fake server answers the turn after `get_context` with a usage limit, then in the second run with a refused sign-in. The client's refresh of that sign-in goes to its own sign-in server, `platform.claude.com`; the proxy passes it, alone, to the fake server through a TLS front that only the session trusts, and the fake server refuses it with `invalid_grant`.

The runs pass when the seat's decision and the table are unchanged after the client ends, no other session or controller takes the seat, the client calls the model no more once it has handled the stop and `--waits` shows the seat no idle call, the client reaches nothing but the fake server and inherits none of the owner's API keys or displays, the seats' home holds no API key, and the console says the session ended with nothing switched to a paid route, gives the seats' home's sign-in command and gives `--resume`.

They print what Claude Code showed, its model turns after the stop, the seat's waits and the connections the proxy refused or passed on; [At a usage limit or after a lost sign-in](../what-clients-do-at-a-seat.md#at-a-usage-limit-or-after-a-lost-sign-in) records them. Each run is kept in `target/tmp/paused-claude-limit/` or `target/tmp/paused-claude-sign-in/`. The Codex check's pause runs are the same, kept in `target/tmp/paused-codex-limit/` and `target/tmp/paused-codex-sign-in/`.

The owner's home in the check is a folder of the test's, holding a shell startup file, Git and GitHub sign-ins and Claude Code instructions that a client could read. The owner's runtime folder, which the owner's environment names, is another, with a listening session bus and a listening messaging socket of the owner's own Claude Code. [Your desktop, your runtime folder and other sessions](../what-clients-do-at-a-seat.md#your-desktop-your-runtime-folder-and-other-sessions) says why each session has a runtime folder of its own. The requests, the system prompt and the `strace` log are kept in `target/tmp/pinned-claude-check/`.

A Claude Code seat starts idle, and the launcher shows one short line for the owner to type into its window; it is typed again only after a hand-over to Claude Code or a restart, `--resume` included. The check types that line into the session once the seat server has listed its tools, as the owner does. Claude Code 2.1.346 sends a prompt given at launch before the seat's tool server connects, so that turn reaches the model with no tools; `MCP_CONNECTION_NONBLOCKING=0`, `alwaysLoad`, `CLAUDE_CODE_MCP_STARTUP_WAIT_MS` and naming the server's tools in `--allowedTools` did not make it wait. A newer version may: rerun the check with the prompt given at launch before relying on it.

The seats' home is signed in as a made-up subscription, with the cached feature flags that make the client offer `EndConversation` and ask for prompt suggestions. What the API adds on the subscription route, such as its `advisor`, and what the owner's own account holds do not show here; [What Claude Code adds on your subscription](../what-clients-do-at-a-seat.md#what-claude-code-adds-on-your-subscription) lists them, and the live probe confirms them.

Before a live Claude Code seat run, run `/usage` in your own Claude Code and accept the share of the weekly limit that remains. Development agents and Claude Code seats share one weekly limit.

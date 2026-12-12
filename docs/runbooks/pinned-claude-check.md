# Check the pinned Claude Code against a fake model server

This check runs the installed Claude Code with a seat's own launch profile and the real seat server, against a fake model server on 127.0.0.1. It shows what reaches the model and what the client's process opens. It spends no quota and uses none of your sign-ins: a stand-in answers the sign-in check, a made-up subscription sign-in signs the requests, and a proxy that refuses every connection catches anything not sent to the fake server.

| | |
| --- | --- |
| **When** | After the Claude Code pin moves, and before each live probe of the seats. |
| **Needs** | The pinned Claude Code on `PATH`, `strace`, `script` (util-linux) and tmux. CI has none of them, so the tests are ignored unless asked for. |
| **Burden** | About a minute. Nothing to read unless it fails. |

Before any live run, run it with `scripts/check-clients claude`, which records the check only when it passes; the launcher plays no Claude Code seat until that record matches the installed version and the table's current launch profile. It runs:

```sh
cargo test --locked -p campaign-table --test pinned_claude -- --ignored --nocapture
```

It passes when:

- every turn of the seat's session offers the model the seat's four tools and nothing else but the client's own `EndConversation`, which nothing removes (see the README's admission section);
- the system prompt holds the seat's part, and nothing from a file in the owner's home;
- the model's call to `get_context` reaches the seat server, so the permission profile lets the seat's tools run without asking;
- `strace` shows the client's processes touched nothing in the owner's home outside the table's data folder or in the owner's runtime folder, connected to nothing beyond this machine and to no X11 or Wayland display, though the owner's environment names one, touched nothing in `/tmp/cc-socks-*`, and kept the client's messaging socket in the session's own runtime folder. Looking at the folders above the data folder, and whether they hold a Git repository, is allowed: finding a path inside the home needs it. Before each session's `HOME` became its seat's folder, Claude Code also listed `~/.claude/skills`, `~/.claude/agents` and the like as project folders above its working folder.

Two more runs pause a seat: the launcher starts Claude Code for a PC seat at a running table, in a tmux window of the check's own, and the fake server answers the turn after `get_context` with a usage limit, then in the second run with a refused sign-in. They pass when the seat's decision and the table are unchanged after the client ends, no other session or controller takes the seat, the client reaches nothing but the fake server and inherits none of the owner's API keys or displays, the seats' home holds no API key, and the console says the session ended with nothing switched to a paid route and gives `--resume`. They print what Claude Code showed and the connections the proxy refused; the README's section on usage limits records them. Each run is kept in `target/tmp/pinned-claude-limit/` or `target/tmp/pinned-claude-sign-in/`.

The owner's home in the check is a folder of the test's, holding a shell startup file, Git and GitHub sign-ins and Claude Code instructions that a client could read. The owner's runtime folder, which the owner's environment names, is another, with a listening session bus and a listening messaging socket of the owner's own Claude Code. Why each session has a runtime folder of its own is in the README's admission section. The requests, the system prompt and the `strace` log are kept in `target/tmp/pinned-claude-check/`.

A Claude Code seat starts idle, and the launcher shows one short line for the owner to type into its window; it is typed again only after a hand-over to Claude Code or a restart, `--resume` included. The check types that line into the session once the seat server has listed its tools, as the owner does. Claude Code 2.1.346 sends a prompt given at launch before the seat's tool server connects, so that turn reaches the model with no tools; `MCP_CONNECTION_NONBLOCKING=0`, `alwaysLoad`, `CLAUDE_CODE_MCP_STARTUP_WAIT_MS` and naming the server's tools in `--allowedTools` did not make it wait. A newer version may: rerun the check with the prompt given at launch before relying on it.

The seats' home is signed in as a made-up subscription, with the cached feature flag that makes the client offer `EndConversation`. What the API adds on the subscription route, such as its `advisor`, and what the owner's own account holds do not show here; the README's admission section lists them, and the live probe confirms them.

Before a live Claude Code seat run, run `/usage` in your own Claude Code and accept the share of the weekly limit that remains. Development agents and Claude Code seats share one weekly limit.

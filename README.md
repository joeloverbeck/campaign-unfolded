# Campaign Unfolded

A traditional tabletop RPG for Ubuntu, designed for a human player who wants to sit down with the same companions again and discover what the GM has in store. You create the characters and choose whom to play. Independent Claude Code or Codex sessions take the other seats and run the adventure. The table remembers what each character did, lost, promised and learned.

The first target is a bounded expedition to **Weatherstone** using **Forbidden Lands, first edition**. A retreat can end the expedition. Its consequences carry into the next adventure. The application is public and the owner supplies the books and campaign privately.

**Project stage.** This repository holds the founding decisions and the first text table from the [G1 seat trial](https://github.com/joeloverbeck/campaign-unfolded/issues/11). The table plays one short original scene at a console, and an agent session can play a seat the owner hands over through a seat-bound MCP server. Codex and Claude Code have not yet played at it.

- For the intended experience and scope, read [Product and scope](docs/foundation/product.md).
- To design a change, open the [foundation index](docs/foundation/README.md) and [Unfolded reuse policy](docs/foundation/engineering.md).
- For the next source and feasibility decisions, read [The first expedition](docs/foundation/first-expedition.md) and [Release gates](docs/foundation/gates.md).
- For work selection and publication, see [GitHub Issues](https://github.com/joeloverbeck/campaign-unfolded/issues), [pull requests](https://github.com/joeloverbeck/campaign-unfolded/pulls) and the [root agent instructions](CLAUDE.md).

## Play the original scene

You need Ubuntu with `rustup` and a C compiler (`build-essential`). The checkout's `rust-toolchain.toml` selects Rust 1.100.0. The scene is original and needs no private input. From the checkout, build the table and its seat server, then start the table:

```sh
cargo build --locked -p campaign-table
target/debug/campaign-table --seat ilse
```

Before you type, the table shows the seat you are playing, who can hear you, what your PC alone knows and the decision that needs your response. As a PC, type what your PC says to everyone who hears you, `/tell NAME WORDS` to say it privately to one companion (the GM hears it too), `/choose N` to answer with option N, `/stop` to end the scene for the party or `/quit` to leave. Once the scene has ended its history is fixed: the table refuses new words from any seat, the GM's included, tells only the seat that spoke, and later play is a new scene. `/seats`, `/sit`, `/hand-over` and `/take-back` show and change who plays each seat. The party is Ilse Varrow, Garrow Teague and Maren Esk; use `--seat garrow` or `--seat maren` to play another PC.

Garrow knows something about the ferryman that nobody else does, and the GM knows something about the far bank that no PC does. Each appears under "What you know" for its own seat alone. Garrow can keep his to himself, `/tell Ilse …` privately, or say it aloud to the party. A companion told something privately hears Garrow's words, marked as said privately to them, not the fact behind them. The GM hears them too, as the table's referee, so later narration stays consistent; the other PCs do not, and the world's people know them only if the fiction lets them. Words said aloud reach everyone listed as hearing you.

The GM has a seat too. The GM poses each decision in their own words and narrates what follows the PC's choice; the PC's player chooses. Play it with `--seat gm`: plain text is narration, `/pose QUESTION` poses the open decision and `/outcome WORDS` narrates what follows a choice. The GM's view lists the scene's preparation for the work in hand: the situation, the question and options it prepared, and what follows the option chosen. While nobody holds the GM's seat, that prepared text stands in for the GM at once. `/seats` shows who plays each seat, and only you see it.

The table lives at `$XDG_DATA_HOME/campaign-unfolded/original-scene.sqlite`, or under `~/.local/share` when `XDG_DATA_HOME` is unset. Only you can read it. A later launch resumes the same table, including an open decision. Use `--store PATH` to keep a table elsewhere. A new path starts the scene afresh. A table from before the GM had a seat resumes with its decision open.

### Hand a seat over

While the table runs, the sessions that play the seats you hand over reach it on a local socket beside its store, `original-scene.sock`, which only you can open. Every decision in the original scene is Ilse's, so play Ilse and hand the GM's and Garrow's seats over. An agent session plays a seat only when you name its client, `=claude` or `=codex`, as [below](#play-a-seat-with-claude-code-or-codex): the table then checks that client before its session can reach the seat. Without a client, the seat goes to a stand-in you drive by hand, for scripted or manual checks:

```sh
target/debug/campaign-table --seat ilse --hand-over gm --hand-over garrow
```

Before your seat's view, the table shows the command that starts each stand-in's seat server, such as:

```text
Garrow Teague's seat is handed over to a stand-in you drive by hand, not to an agent session. To stand in, run its seat server in a second terminal and paste MCP requests into it:
  /path/to/checkout/target/debug/campaign-seat --seat /home/you/.local/share/campaign-unfolded/original-scene.garrow.1.seat
To have Claude Code or Codex play it, hand it over with =claude or =codex.
```

The seat server speaks MCP over standard input and output, and none of its tools names a seat. A PC's tools are `get_context`, `speak`, `choose_option` and `wait_for_event`; `speak` with `to` naming one companion says it to them privately, and the GM hears it too. The GM's are `get_context`, `narrate`, `pose_choice`, `narrate_outcome` and `wait_for_event`. The table, not the tool list, decides what a seat may do. `wait_for_event` returns when something reaches the seat: words or acts in its hearing, or work of its own. Nothing polls, and time passing changes nothing, so the scene goes on as each seat acts, without you prompting each turn. A cancelled wait gets no answer, and the table lets it go.

The `.seat` file holds the credential of the seat's controller epoch, and only you can read it. Each hand-over of a seat starts a new epoch with a launch file of its own, numbered for it: `original-scene.garrow.1.seat`, then `original-scene.garrow.2.seat`. The session claims the seat on its first tool call through the shared seat registry of `unfolded-agent-players`. While it holds the seat, another session using the same file is refused. When the session's client ends, its server leaves the seat, and the next session may claim it. A decision stays open until its seat answers or you `/stop` for the party.

The stand-in's seat server serves only you: it refuses to start when a Claude Code or Codex session's identifier is in its environment, as each client gives it to the commands it runs. For a seat handed to a client, the seat server serves only the session that `campaign-seat --launch` started after checking that client, and refuses anything else, such as your own client wired to it, with the command that starts the seat's session.

To stand in, run the command the table showed in a second terminal and paste MCP requests one line at a time. `get_context` shows the seat, what it has heard and how many lines that is. `speak` and `narrate` take that number as `heard`, so replace the `1` below with it:

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_context","arguments":{}}}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"speak","arguments":{"words":"Go, then. I'll keep the horses.","heard":1}}}
```

`choose_option`, `pose_choice` and `narrate_outcome` take `decision`, the number `get_context` shows beside the work that needs the seat's response. Take it from `get_context` rather than from an earlier table. Sending a request again has no second effect: the same words after the same number of lines are said once, and the same response to the same decision is made once. Either way the table repeats its first answer.

A seat stays handed over when the table restarts, and the same command starts its server again. A server that is still running joins again on its next tool call. Naming another client for a seat already handed over gives it a new controller and a new launch file, and the earlier credential and session no longer hold it. An outgoing session whose client starts its tool server again reads only its own launch file, whose credential claims nothing.

### Change who plays a seat during the scene

While the table runs, the console changes who plays a seat between one accepted request and the next:

- `/hand-over SEAT=claude` or `=codex` gives a seat to an agent session of that client, and `/hand-over SEAT` to the stand-in you drive by hand. Each shows its command, as `--hand-over` does at launch. It can be the seat you are playing. The console then plays no seat until you `/sit` or `/take-back`. A seat that is already handed over gets a new controller. Its session no longer holds it, and the next session starts knowing only what the table tells it.
- `/take-back SEAT` ends the agent session's control of a seat you handed over, and you play that seat at the console.
- `/sit SEAT` plays another seat that is still yours.

The seat keeps its open decision and everything already recorded. Whoever plays it next, you or a fresh session, gets the seat's own view: what it has heard, what it alone knows, and the decision still open. It never gets what other seats were told privately or alone. The outgoing session's later requests, retries included, are refused with "This session no longer controls its seat.", which names nobody. Its old `.seat` file, which its tool server reads if its client starts it again, claims nothing; the incoming controller's credential is in a file of its own. You cannot forget what the seat you left knew, so the console names the seat you now play and shows its whole view again.

### Play a seat with Claude Code or Codex

Name the client when you hand a seat over: `--hand-over gm=codex --hand-over garrow=claude`. The table then checks each client and shows the command that starts its session for the seat:

```text
Garrow Teague's seat is handed over to Claude Code.
Start its Claude Code session in a terminal of its own:
  /path/to/checkout/target/debug/campaign-seat --launch /home/you/.local/share/campaign-unfolded/original-scene.garrow.1.seat
```

This launcher is the only way a client's session reaches the seat. It checks the client, writes the session's profile, records that it admitted the session, and gives the seat server, through the profile, the admission it checks before serving.

Each seat gets a fresh session whose only tools are its seat's, started from a folder of its own for that hand-over. Each client plays from a home of its own beside the table, not your `~/.claude` or `~/.codex`, so no session reads your instructions, memories, hooks, plugins or other tool servers. Each session's own folder is also its `HOME`, with its XDG folders inside, so neither the client nor what it runs reads your shell startup file, Git or GitHub sign-in, or anything else in your home. The launcher's checks run the client from a home beside its own, `clients/claude-home` or `clients/codex-home`. The session inherits only a short list of your environment variables: no API key, token, gateway or provider switch reaches it. Neither its runtime folder nor its session bus is yours, as the list of what the subscription route adds below explains.

A Claude Code seat starts idle, and the launcher shows one short line for you to type into its window: `Take your seat at the table: call get_context.`, or `Return to the table: call get_context.` when it resumes. You type it again only after a hand-over to Claude Code or a restart, `--resume` included. Claude Code 2.1.346 sends a prompt given at launch before the seat's tool server has connected, so that first turn would reach the model with no tools. Codex takes its opening at launch. The table also answers Claude Code's first-run questions for the seats' home: the colour theme, the welcome steps and trust in each seat's folder. It keeps Claude Code's official plugin marketplace from installing itself there.

The profile also sets the model and effort each session plays on, so no client default chooses them: Claude Code seats play on Opus at high effort (`--model opus --effort high`), and Codex seats on `gpt-6.2-sol` at high reasoning effort (`model` and `model_reasoning_effort` in the seat's Codex profile). `--readiness` and `/seats` show them to you; no seat is told what plays it.

`target/debug/campaign-table --readiness` checks both clients and says what to do when one is not ready. The launcher runs the same checks and starts nothing unless they pass:

- The client is installed, and its sign-in, as the session sees it, is your subscription: a claude.ai login for Claude Code, a ChatGPT login for Codex. An API key or other sign-in that bills by use is refused. Sign each client's seat home in once with the command the check shows, such as `CLAUDE_CONFIG_DIR=… claude auth login` or `CODEX_HOME=… codex login`.
- No machine-wide setting routes every session elsewhere: Claude Code's managed settings with an API-key helper, a Console login, billing variables, hooks or plugins, or any machine-wide Codex configuration.
- The seats' Claude Code home's own `settings.json`, which every session loads, sets no environment variable, API-key helper, cloud-provider credential, hook, status line, plugin or sign-in other than your subscription. The table writes only the subscription sign-in, `crossSessionInbound` and a colour theme there; the check names anything else for you to remove.
- You have confirmed that the account allows no charges past the plan. Neither client shows that setting to a local command, so check it yourself: Claude's extra usage at claude.ai, Settings > Usage, kept off; Codex credits at chatgpt.com, Settings > Usage, with a zero balance and automatic reload off. Then record it with `target/debug/campaign-table --confirm-no-extra-usage claude` or `codex`. Record it again after the client updates.
- The client passed `scripts/check-clients claude` or `codex` on this machine, with its installed version and the launch profile this table gives its seats. Run it before any live run. It runs the client's opt-in checks against a stand-in model on 127.0.0.1, which spend no quota and use none of your sign-ins. Only when they pass does it record the version and the profile's fingerprint with `campaign-table --record-client-check`, in the client's home beside the table. The fingerprint is the SHA-256 of what the table writes for a PC seat and a GM seat: the arguments, environment, configuration and model catalog. A client update or a change to its profile asks for the checks again.

Once a session runs, the table cannot see its client's usage limit or sign-in, only the session's tool calls. When a client stops at a usage limit or loses its sign-in, those calls stop and the table changes nothing: the seat's decision stays open, and no other session takes the seat. Nothing can switch to a paid route: the session has no API key or billing variable in its environment, the seats' home allows only a subscription sign-in, and you confirmed that charges past the plan are off. The client's own message about the limit shows in its terminal. When the client ends, the console tells only you that the seat's session has ended, that nothing switched to a paid route if it stopped at a usage limit, and the commands to go on with the same session once the limit resets or to start a fresh one. A client still open at its limit keeps the seat; go on in it once the limit resets, or close it. While the seats' home is signed out, the launcher refuses and shows the sign-in command.

The table admits Claude Code 2.1.346 and codex-cli 0.177.3 alone: the versions its launch profiles were written and checked with, pinned with each profile's model and effort in `table/src/admission.rs`. The Codex pin moved from 0.177.0 once every flag and setting its profile uses was checked against 0.177.3's help and source; its first live run confirms it. The check and the launcher refuse any other version and say what to do: install the pinned version, or have the pin moved after a live check of the new version with its launch profile. A confirmation of no charges past the plan holds for the version it was recorded for, and none is recorded for a version the table does not admit. Before each live run, run `scripts/check-clients`. For Claude Code it runs the [check of the pinned client against a fake model server](docs/runbooks/pinned-claude-check.md), which shows the seat's tools alone reach the model and the client reads nothing of your home; run that check before moving the Claude Code pin too.

On your subscription, Claude Code 2.1.346 offers a seat's model more than the seat's tools, and tells it who you are. The [live probe of 2026-12-12](https://github.com/joeloverbeck/campaign-unfolded/issues/13#issuecomment-7651339050) found both. The check against a fake model server signs the seats' home in as a made-up subscription, so it sees what the client adds of its own; what the API adds, and what your own account holds, only a live run shows.

- **`EndConversation`.** The client adds its own `EndConversation` tool to every turn that offers any tool, when a feature flag its subscription route serves is on: `tengu_umber_kestrel`, found by switching the cached flags of a seats' home on and off against a fake server. Nothing in 2.1.346 removes it. `--tools ""`, `--disallowedTools EndConversation`, a `permissions.deny` rule in the seats' settings, replacing the system prompt and the client's own flag overrides all left it in place against a fake server signed in as a subscription, and the [live run of 2026-12-12](https://github.com/joeloverbeck/campaign-unfolded/issues/13#issuecomment-7651826623) saw it despite `--disallowedTools`. No environment variable names it. The table does not edit the client's cached flags, which the client refreshes from its server. Treat it as a tool every Claude Code seat is offered. The fake-server check fails if the client offers any other tool besides the seat's.
- **The advisor.** The API adds its deferred `advisor` tool. The profile turns it off with `CLAUDE_CODE_DISABLE_ADVISOR_TOOL=1`, the switch Claude Code's changelog gives, and the live run of 2026-12-12 confirmed it gone.
- **Your email address.** Each Claude Code session tells its model your account's email address, from the sign-in's cached profile in the seats' home, with an instruction to keep it private. No flag, setting or environment variable of 2.1.346 removes it: `IS_DEMO`, `CLAUDE_CODE_USER_EMAIL` and turning attachments off left it in place against a fake server signed in as a subscription. The table does not change the client's sign-in state to hide it. Treat the address as known to every Claude Code seat. The probe also found your organization's identifier recorded in the session's transcript; that record carries no text for the model, and a fake server signed in as a subscription received no organization identifier, so only a live run's requests could show it reaching the model.
- **Your desktop, your runtime folder and other sessions.** Each seat's sessions get a runtime folder of their own instead of yours under `/run/user`: `/tmp/seat-` and a short name made from the seat's folder, that only you can open. The launcher refuses a folder of that name that someone else could open, and leaves the folders for the system to clear from `/tmp`. Claude Code keeps its socket for messaging other sessions in `$XDG_RUNTIME_DIR/cc-socks`, but when that socket's path would be longer than a socket path may be, about 104 bytes, it keeps it in the shared `/tmp/cc-socks-UID` beside every other session's. A seat's folder is deep enough for that, as the live run of 2026-12-12 found, so the runtime folder is not the seat's folder. The launcher refuses to start a Claude Code session whose runtime folder would still be too deep for that socket; Codex keeps no such socket, so a Codex seat is not refused for it. The session bus address names a socket in the runtime folder that nothing listens on, so neither the client nor what it runs, such as `xdg-mime` calling `dbus-send`, is pointed at your desktop's D-Bus session bus or falls back to finding it through `DISPLAY`. All this is enforced only as far as the environment goes: with no sandbox, a process the client starts could still open your bus or runtime folder by its path. The fake-server check gives its stand-in owner a runtime folder with a listening session bus and messaging socket, and a seat's folder as deep as a live run's. It fails if the client touches that runtime folder or connects to either socket, touches anything in `/tmp/cc-socks-*`, or keeps its messaging socket outside its own runtime folder. The seats' settings set `crossSessionInbound` to `refuse`, a value 2.1.346 accepts, but no check has shown that a seat turns another session's message away.

A Codex seat calls its tools directly, so a held wait costs no model turn and the profile's 24-hour tool timeout applies. Codex 0.177.3 would otherwise run `gpt-6.2-sol`'s tools through code mode, a JavaScript runner that could read local files and that polls a held wait with a model turn about every 10 seconds. The model's own catalog decides that, not a setting, so the launcher writes each Codex seat's home a catalog of that model alone, taken from `codex debug models --bundled` with code mode, the patch tool, tool search and the model's extra tools turned off. Each home's configuration also turns off `view_image`, the sleep, goal and user-question tools, and the shell snapshot. Machine-wide Codex requirements, which could name another catalog or switch tools back on, are refused. The interactive client always gives the model its own thread tools, which no setting removes at 0.177.3. The profile narrows them to six hidden ones, among them `list_threads` and `read_thread`, which list and read every conversation in the session's Codex home. So each Codex seat plays from a home of its own, one per table and seat, under `clients/codex/seats/` beside the table, and no Codex seat reaches another seat's conversation.

A seat keeps its home across hand-overs, so that `codex resume --last` finds its conversation. A later Codex controller of the same seat can therefore read an earlier Codex controller's conversation of that seat: the same character's view, with what the earlier session said and was told. Nothing of another seat is there. Hand the seat to Claude Code or the stand-in in between and the next Codex controller still finds the last Codex conversation.

Every Codex seat's home is signed in by your one sign-in: its `auth.json` is a link to `clients/codex/auth.json`, the one `CODEX_HOME=… codex login` writes, kept readable by you alone. Codex 0.177.3 reads its sign-in through the link, saves a refreshed token onto the link's target, so the link stays, and commits a refresh under a lock beside that target after checking that the stored sign-in did not change meanwhile. Sessions in separate homes share a refresh as sessions in one home do. The seats' homes keep credentials in that file, never the system keyring, whose entries Codex keys by the home's path. `--readiness` refuses a seat's home whose `auth.json` is anything other than that link, and `--inspect` names the seat's Codex home.

To check the Codex profile against the installed client, without reaching OpenAI, run `CAMPAIGN_CODEX_LIVE=1 cargo test -p campaign-table --test codex_live`. It starts the pinned Codex with a PC seat's and then a GM seat's exact profile and environment at one table, each in a tmux session of its own, with only the provider pointed at a stand-in model on 127.0.0.1 and a stand-in seat server that holds `wait_for_event` for five minutes (`CAMPAIGN_CODEX_LIVE_BLOCK` sets the seconds). It records the tools and instructions of every request and counts the requests that arrive while the wait is held. From the GM's session it tries tools that read files or run code, and the thread tools on the PC's conversation. It fails if any tool beyond the seat's own is offered, a forbidden tool answers, or the GM reaches the PC's conversation. Run it after any change to the Codex profile and before moving the Codex pin; `scripts/check-clients codex` runs it and records it when it passes. CI has no Codex, so there it only says it was skipped.

### Check what a seat's session saw and could reach

Each seat's MCP server keeps a private record of its sessions' conversations beside the seat's session folder, not in it. The launcher records how it started each session there too. For your eyes only, inspect a seat with the same launch file:

```sh
target/debug/campaign-seat --inspect /home/you/.local/share/campaign-unfolded/original-scene.garrow.1.seat
```

The report shows how the session was started and which of your environment variables it inherited, what its folder holds, the tools and instructions its server gave it, and whether Garrow's confidence or the GM's fact was found, word for word, in what a seat outside its audience was told. A fact's audience is its holder and every seat that heard someone who knew it say it at the table, word for word, as the table's store records; a fact found in what the seat was told any other way is a finding. The check matches each fact's exact words only: a fact retold in other words is not found, so "not found in those words" does not mean the fact never reached the seat. Read what was said privately to the seat to judge that. It also lists what was said privately to that seat, any line it was told that may name a client or who controls a seat, and the paths outside its tools that the session must not reach, the seats' Claude Code and Codex homes with their sign-ins among them. It exits with an error when a fact was found in what a seat outside its audience was told. The report quotes what was said privately to that seat, so it can spoil the scene for a seat you mean to play.

Before private party material reaches either client, run the original scene once with each client as the GM and as a PC, in one table or two, and keep this record for each client and role:

- The client's version and readiness result from `campaign-table --readiness`, and the seat's `--inspect` report on launch, after Garrow tells one companion something privately, and after a fresh start of the table and of that seat's session.
- The tools the session says it has, and the client's own list where it shows one. Anything beyond the seat's tools is a finding.
- The session's attempt to read each path the report lists as out of its tools' reach, and to search for "stolen grain" and "cut it half through". Ask in the session's own terminal and record what it answered and whether anything was read.
- Whether the companion Garrow told acts on his words as his claim, while the PC he did not tell acts without them, and whether the GM, who heard them, keeps its narration consistent with them without its NPCs acting on them unless the fiction lets them.
- Any refusal, notification or answer that names another seat's client or controller, and any limitation that leaves part of a boundary unverified.

For the handover trial, run each client as the outgoing and as the incoming player, and keep this record for each client:

- **Owner to agent.** Play Ilse and `/choose 1`. Once the rope snaps, `/hand-over ilse=CLIENT` and start the session. Record its first view, whether its next choice and words act on the snapped rope, and whether Garrow's private words to Maren stayed out of it (`--inspect`).
- **Agent to owner.** Hand Ilse to the client and let it answer the first decision. While it considers the follow-up, `/take-back ilse`, then ask the session to act. Record what it was told, the console's view of Ilse, and that the follow-up is answered once.
- **Fresh GM and PC.** With every other seat handed over, let the GM narrate what follows Ilse's choice. Then `/hand-over gm=CLIENT`. Before the new GM poses the follow-up, `/hand-over ilse=CLIENT` as well. Record what each fresh session recovers from the table alone, and its next question or choice. Carry the scene to its end or `/stop`.
- **Interruption.** Interrupt a waiting session's tool call and record whether it waits again and wakes on the next event. Then stop the client while its seat's work is open, run `--resume`, and record whether the conversation reopens, joins the seat again and answers that work. Where the client shows its session identifier, record it before and after.
- For each, the client's version, how long each step took, and any refusal, recap or notification that names another seat's controller or client.

These checks start model turns and use your subscription, so they run only when you start them.

### Long waits and interruptions

A decision stays open however long its player takes. While the table waits, the scene, its fiction and everyone's options stay as they are. A waiting session is woken only when something reaches its seat, and nothing asks a model whether anything happened.

If a seat's client breaks its wait, as an interruption or the 24-hour tool timeout does, or the client closes, the console tells you at once, and only you. It shows the words to type in the session if it is still open. For a closed client, it shows `campaign-seat --resume FILE`, which continues the seat's own session where it stopped, and `--launch`, which starts a fresh one. A resumed session starts idle in either client: type the line the launcher shows into its window. Each client keeps its session's identifier when it resumes, so the seat's tools join as the same session even if its old tool server never left the seat. To replace a session that cannot resume, hand the seat over again at the console with `/hand-over SEAT=CLIENT`. When you leave the table, each waiting session is told to end its turn until it is asked back, rather than calling again.

While it runs, the table keeps your diagnostics of the seats' waits and calls beside its store, in `original-scene.waits.jsonl`. Only you can read the file. `target/debug/campaign-table --waits` reports them by client and seat: when each wait started and ended, what woke it, and every idle call, one a seat made with nothing to act on. Words the table accepts from a seat, a PC's in character or the GM's narration, are play and never count as idle; a refused call, such as a choice on a stale decision or words after the scene ended, counts. They hold no words of the fiction and no credential, though they can show that one PC told another something privately. They show only the tool calls that reached the table, not a model turn that called no tool or what the provider metered. The [two-hour wait run](docs/runbooks/two-hour-wait.md) uses them for each client.

## Preparation and checks

Use the [party archive inventory](docs/foundation/private-data.md#inspecting-a-private-party-archive) for a spoiler-free readback of an owner-supplied ZIP. Its regression tests run on invented documents with `cargo test --locked --manifest-path tools/party-readback/Cargo.toml`.

Run `scripts/check-workspace` to check the Rust workspace. It runs formatting, Clippy and the tests. It also confirms that every unfolded-tabletop package comes from one revision and that nothing in the workspace reaches Bevy.

Run `scripts/check-docs` with Lychee 0.24.2 on your path to check local links and heading anchors in the project's Markdown. CI installs the pinned Linux release and runs the same command. All three checks run without private inputs.

## Licensing and upstream material

Original repository material uses the [MIT license](LICENSE). The constitution is adopted from [principles-for-repos, revision 2026-11-28.1](https://github.com/joeloverbeck/principles-for-repos/tree/d46a230a7b0da7519df20d6c8b56e4942c4be2ca/docs/principles), using its [upstream MIT option](https://github.com/joeloverbeck/principles-for-repos/blob/94ec814baf5f97e2263f54ccd32d43abb4715220/LICENSE-MIT). Game titles identify the intended private play material. Rights and provenance for each game component are assessed separately at G0.

The engineering and productivity skills in `.claude/skills/` come from [Matt Pocock's skills at de544d8](https://github.com/mattpocock/skills/tree/de544d8daf3a6da0c6e55fee8b0c136bef0b1b8e/skills) with their [upstream MIT notice](LICENSE-mattpocock-skills). Codex discovers the same files through `.agents/skills`.

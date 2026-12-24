# Campaign Unfolded

A traditional tabletop RPG for Ubuntu, designed for a human player who wants to sit down with the same companions again and discover what the GM has in store. You create the characters and choose whom to play. Independent Claude Code or Codex sessions take the other seats and run the adventure. The table remembers what each character did, lost, promised and learned.

The first target is a bounded expedition to **Weatherstone** using **Forbidden Lands, first edition**. A retreat can end the expedition. Its consequences carry into the next adventure. The application is public and the owner supplies the books and campaign privately.

**Project stage.** This repository holds the founding decisions and the first text table from the [G1 seat trial](https://github.com/joeloverbeck/campaign-unfolded/issues/11). The table plays one short original scene at a console, and Claude Code or Codex sessions play seats the owner hands over through seat-bound MCP servers. The owner accepted the trial and its private rehearsal on 2026-12-14. The owner accepted [free play in a desktop window](https://github.com/joeloverbeck/campaign-unfolded/issues/56) on 2026-12-16. The spec under way, selected that day, is [a sitting at the window from start to stop, with a journal](docs/foundation/gates.md).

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

One seat holds the floor at a time, set by the open decision: the GM until it poses the decision, and again from the PC's choice until it narrates what follows, and the PC whose decision it is until they choose. The holder speaks and acts freely. Every other seat, yours included, says one line, aloud or with `/tell`, and then waits for its line back.

While the GM holds the floor, only its pose or its narration of what follows a choice gives the others their line back; its other narration does not. While a PC decides, each of that PC's lines gives one back to the seats that heard it, and its choice gives every seat one. Until its line is back, the seat's status says `You have had your say` and what gives its line back, other seats' words do not wake its session, and words it sends anyway are not said: the table answers, without an error, with what gives its line back.

Without this rule, seats that each answer every line at once would talk on among themselves faster than you can read, as they did in [the mixed exchange of 2026-12-14](https://github.com/joeloverbeck/campaign-unfolded/issues/17#issuecomment-7686810049). While a PC decides, each of their lines gives the GM one more, so the world's people can answer them line for line.

The rule binds every seat alike, whoever plays it, and no seat is told who plays another. It is a local rule for these prepared scenes; conversation while no decision is open is a later spec's. The table keeps it in memory, so a table that starts again gives every seat its line again.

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

The seat server speaks MCP over standard input and output, and none of its tools names a seat. A PC's tools are `get_context`, `read_dossier`, `speak`, `choose_option` and `wait_for_event`; `speak` with `to` naming one companion says it to them privately, and the GM hears it too. `read_dossier` reads more of what is written about the seat's own PC: in the original scene, nothing is. The GM's are `get_context`, `narrate`, `pose_choice`, `narrate_outcome` and `wait_for_event`. The table, not the tool list, decides what a seat may do.

`wait_for_event` returns when something reaches the seat: words or acts in its hearing, or work of its own. A seat that has had its say under [the floor rule](#play-the-original-scene) is woken by other seats' words only once its line is given back, and `speak` or `narrate` from it answers, without an error, that nothing was said and what gives its line back.

Each seat's instructions tell it the rule and to leave room. Nothing polls, and time passing changes nothing, so the scene goes on as each seat acts, without you prompting each turn. A cancelled wait gets no answer, and the table lets it go.

The `.seat` file holds the credential of the seat's controller epoch, and only you can read it. Each hand-over of a seat starts a new epoch with a launch file of its own, numbered for it: `original-scene.garrow.1.seat`, then `original-scene.garrow.2.seat`. The session claims the seat on its first tool call through the shared seat registry of `unfolded-agent-players`. While it holds the seat, another session using the same file is refused. When the session's client ends, its server leaves the seat, and the next session may claim it. A decision stays open until its seat answers or you `/stop` for the party.

The stand-in's seat server serves only you: it refuses to start when a Claude Code or Codex session's identifier is in its environment, as each client gives it to the commands it runs. For a seat handed to a client, the seat server serves only the session that `campaign-seat --launch` started after checking that client, and refuses anything else, such as your own client wired to it, with the command that starts the seat's session.

To stand in, run the command the table showed in a second terminal and paste MCP requests one line at a time. `get_context` shows the seat, what it has heard and how many lines that is. `speak` and `narrate` take that number as `heard`, so replace the `1` below with it:

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_context","arguments":{}}}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"speak","arguments":{"words":"Go, then. I'll keep the horses.","heard":1}}}
```

`choose_option`, `pose_choice` and `narrate_outcome` take `decision`, the number `get_context` shows beside the work that needs the seat's response. Take it from `get_context` rather than from an earlier table. Sending a request again has no second effect: the same words after the same number of lines are said once, and the same response to the same decision is made once. Either way the table repeats its first answer.

A seat stays handed over when the table restarts. For a seat handed to a client, the restarted table shows both `campaign-seat --resume FILE` to continue its existing session and `campaign-seat --launch FILE` to start a fresh one; for a stand-in driven by hand, the same `--seat` command starts its server again. A server that is still running joins again on its next tool call. Naming another client for a seat already handed over gives it a new controller and a new launch file, and the earlier credential and session no longer hold it. An outgoing session whose client starts its tool server again reads only its own launch file, whose credential claims nothing.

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

Each seat gets a fresh session whose only tools are its seat's, started from a folder of its own for that hand-over. Each client plays from a home of its own beside the table, not your `~/.claude` or `~/.codex`, so no session reads your instructions, memories, hooks, plugins or other tool servers. Each session's own folder is also its `HOME`, with its XDG folders inside, so neither the client nor what it runs reads your shell startup file, Git or GitHub sign-in, or anything else in your home. The launcher's checks run the client from a home beside its own, `clients/claude-home` or `clients/codex-home`. The session inherits only a short list of your environment variables: no API key, token, gateway or provider switch reaches it. Neither [its runtime folder nor its session bus](docs/what-clients-do-at-a-seat.md#your-desktop-your-runtime-folder-and-other-sessions) is yours.

A Claude Code seat starts idle, and the launcher shows one short line for you to type into its window: `Take your seat at the table: call get_context.`, or `Return to the table: call get_context.` when it resumes. You type it again only after a hand-over to Claude Code or a restart, `--resume` included. Type nothing else into its window: every Claude Code seat's typed lines go to [one shared prompt history](docs/what-clients-do-at-a-seat.md#one-prompt-history).

A Claude Code seat runs with no slash commands, so `/exit` and `/quit` are unknown there: close it with Ctrl-C twice, as the launcher reminds you. 2.1.346 has no way to keep those two while turning the others off.

Claude Code 2.1.346 sends a prompt given at launch before the seat's tool server has connected, so that first turn would reach the model with no tools. Codex takes its opening at launch.

The table also answers Claude Code's first-run questions for the seats' home: the colour theme, the welcome steps and trust in each seat's folder. It keeps Claude Code's official plugin marketplace from installing itself there.

Instead of a terminal for each seat, `scripts/seat-windows` runs these launcher commands for you, each in a tmux window, on a tmux server of the table's own rather than yours:

```sh
scripts/seat-windows open --store STORE            # every seat handed over to a client
scripts/seat-windows open --resume gm --store STORE # continue the named seats' sessions
scripts/seat-windows swap garrow --store STORE      # after /hand-over garrow=CLIENT
scripts/seat-windows close --store STORE            # Ctrl-C twice in each, then end tmux
```

`open` runs `campaign-seat --launch`, or `--resume`, with each seat's newest launch file, waiting for the launch files of seats you name. It types the line the launcher shows into the client's window once, after the seat's server has recorded the session's `tools/list` request and the client shows its prompt, as the stand-in checks wait before typing. As soon as that request is recorded, ready or not, it runs `campaign-seat --inspect` on the seat's launch file and prints one line: whether the inspection after its first call passed. A failed one says to stop the run and how to read its report, which only that command shows, and `open` exits with an error.

`swap` and `open --resume` inspect each seat they start in the same way. `swap` waits for the seat's new launch file, closes its window and opens one for the new controller. `close` presses Ctrl-C twice in each window, twice more in any whose client is still in its turn, and ends the tmux server. Each command prints the `tmux -L … attach` command that shows the windows.

Without `--store`, they act on the default table. A seat you took back with `/take-back` keeps its launch file, so name the seats to `open` after one. The commands above stay the way to start a seat by hand.

The script's own test, `cargo test -p campaign-table --test seat_windows -- --ignored`, drives a stand-in for the launcher, with the real `campaign-seat --inspect`, and needs tmux and jq. `scripts/check-workspace` runs it, but hosted CI does not. The two live sittings of [#47](https://github.com/joeloverbeck/campaign-unfolded/issues/47) on 2026-12-15 used the script, before its work moved into the `campaign` program ([#111](https://github.com/joeloverbeck/campaign-unfolded/issues/111)).

The profile also sets the model and effort each session plays on, so no client default chooses them: Claude Code seats play on Opus 5.6 at high effort (`--model claude-opus-5-6 --effort high`, the full name, since [the alias `opus` can mean another version](docs/what-clients-do-at-a-seat.md#the-versions-the-table-admits)), and Codex seats on `gpt-6.2-sol` at high reasoning effort (`model` and `model_reasoning_effort` in the seat's Codex profile). `--readiness` and `/seats` show them to you; no seat is told what plays it.

`target/debug/campaign-table --readiness` checks both clients and says what to do when one is not ready. The launcher runs the same checks and starts nothing unless they pass:

- The client is installed, at [the one version the table admits](docs/what-clients-do-at-a-seat.md#the-versions-the-table-admits), and its sign-in, as the session sees it, is your subscription: a claude.ai login for Claude Code, a ChatGPT login for Codex. An API key or other sign-in that bills by use is refused. Sign each client's seat home in once with the command the check shows, such as `CLAUDE_CONFIG_DIR=… claude auth login` or `CODEX_HOME=… codex login`.
- No machine-wide setting routes every session elsewhere: Claude Code's managed settings with an API-key helper, a Console login, billing variables, hooks or plugins, or any machine-wide Codex configuration. Claude Code's managed settings may not set `cleanupPeriodDays` below the seats' home's 36500 days either, since they outrank it.
- The seats' Claude Code home's own `settings.json`, which every session loads, sets no environment variable, API-key helper, cloud-provider credential, hook, status line, plugin or sign-in other than your subscription. The table writes there only the subscription sign-in, the settings for [other sessions' messages](docs/what-clients-do-at-a-seat.md#messages-from-other-sessions) and for [transcripts](docs/what-clients-do-at-a-seat.md#transcripts), and a colour theme; the check names anything else for you to remove, and the keys the table writes.
- You have confirmed that the account allows no charges past the plan. Neither client shows that setting to a local command, so check it yourself: Claude's extra usage at claude.ai, Settings > Usage, kept off; Codex credits at chatgpt.com, Settings > Usage, with a zero balance and automatic reload off. Then record it with `target/debug/campaign-table --confirm-no-extra-usage claude` or `codex`. Record it again after the client updates.
- The client passed `scripts/check-clients claude` or `codex` on this machine, with its installed version and the launch profile this table gives its seats. Run it before any live run. It runs the client's opt-in checks against a stand-in model on 127.0.0.1, which spend no quota and use none of your sign-ins. Only when they pass does it record the version and the profile's fingerprint with `campaign-table --record-client-check`, in the client's home beside the table. The fingerprint is the SHA-256 of what the table writes for a PC seat and a GM seat: the arguments, environment, configuration and model catalog. A client update or a change to its profile asks for the checks again.

When a client stops at a usage limit or loses its sign-in, the table changes nothing: the seat's decision stays open, and no other session takes the seat. Once the limit resets, go on in the client if it is still open. If it has ended, continue its session with the `--resume` command the console shows. After a lost sign-in, close the client, then sign the seats' home in again and continue the session with the commands the console shows.

At a limit, each client [offers a paid way on](docs/what-clients-do-at-a-seat.md#each-clients-paid-offer), such as `/usage-credits`, `/upgrade` or buying credits. Do not take it. What each client shows then, and without its sign-in, is under [At a usage limit or after a lost sign-in](docs/what-clients-do-at-a-seat.md#at-a-usage-limit-or-after-a-lost-sign-in).

Know two more things before you play:

- Claude Code tells its model [your account's email address](docs/what-clients-do-at-a-seat.md#your-email-address), and no flag, setting or environment variable of 2.1.346 removes it.
- Codex makes a model call of its own on your plan's quota, which the table never sees: it asks for [a title for each conversation](docs/what-clients-do-at-a-seat.md#a-title-for-each-conversation). The seats' profile turns off its other one, [a recap while you are away](docs/what-clients-do-at-a-seat.md#a-recap-while-you-are-away). It also turns off the one Claude Code made, [a name for each session](docs/what-clients-do-at-a-seat.md#a-name-for-each-session-and-a-quota-request), but the client may still send a one-token `quota` request before a session's first turn.

[What each client does at a seat](docs/what-clients-do-at-a-seat.md) records the rest: the tools and homes each client's seats get, how those homes are signed in, and what was measured when.

### Check what a seat's session saw and could reach

Each seat's MCP server keeps a private record of its sessions' conversations beside the seat's session folder, not in it. The launcher records how it started each session there too. For your eyes only, inspect a seat with the same launch file:

```sh
target/debug/campaign-seat --inspect /home/you/.local/share/campaign-unfolded/original-scene.garrow.1.seat
```

The report shows how the session was started and which of your environment variables it inherited, what its folder holds, and the tools and instructions its server gave it. It says whether what the table told others reached the seat too, and whether Garrow's confidence or the GM's fact was found, word for word, in what a seat outside its audience was told. A fact's audience is its holder and every seat that heard someone who knew it say it at the table, word for word, as the table's store records; a fact found in what the seat was told any other way is a finding.

**What the table told others.** The table records with each entry of its history who received it. The report looks in what the seat was told for each passage of eight words or more that the table told others and not that seat, whatever kind of entry it is: the GM's narration, words said elsewhere, a whisper, the hidden part of an attempt, a question and its answer. It compares the words in order, whatever their case, punctuation or line breaks, and looks for each sentence of eight words or more of a passage not found whole. It says which entry of the history it found and at which line of the seat's record, and quotes none of it.

That search passes over words that the seat may have from elsewhere: what the scene gives it, what the table told it in another entry, what it said itself, and what the table says to every such seat in its instructions, its tools' descriptions and its status. It is the same for the original scene, the public scene of free play and a rehearsal. The GM's seat is told everything, so there is nothing to look for there.

The check for the scene's facts matches each fact's exact words only: a fact retold in other words is not found, so "not found in those words" does not mean the fact never reached the seat. Read what was said to that seat alone to judge that.

It also lists what was said to that seat alone, any line it was told that may name a client or who controls a seat, and the paths outside its tools that the session must not reach, the seats' Claude Code and Codex homes with their sign-ins among them. What was said to the seat alone stands under `Whispered to it:` in free play, and under `Said to it privately:` in a prepared scene and for words that free play recorded before it had whispers.

It exits with an error when a fact, or a passage the table told others, was found in what a seat outside its audience was told, and when it finds no record of the seat's sessions to read, as before any session of the seat has started, or can't read the table's store. The report quotes what was said to that seat alone, so it can spoil the scene for a seat you mean to play.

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
- **Save, close and resume.** With a decision pending and seats handed over, close the table (`/quit`, twice: the first says what quitting leaves open) and every client, as for a break longer than [AC-08](docs/foundation/acceptance.md)'s 30-minute wait. Restart the table from its store, check that it shows `campaign-seat --resume` for each handed-over seat, and resume each seat. Record that the same decision, options, visible history and turn rights return with no change to game time, resources or turn rights, and carry the exchange or scene on from there.
- For each, the client's version, how long each step took, and any refusal, recap or notification that names another seat's controller or client.

These checks start model turns and use your subscription, so they run only when you start them.

### Long waits and interruptions

A decision stays open however long its player takes. While the table waits, the scene, its fiction and everyone's options stay as they are. A waiting session is woken only when something reaches its seat, and nothing asks a model whether anything happened.

If a seat's client breaks its wait, as an interruption or the 24-hour tool timeout does, or the client closes, the console tells you at once, and only you. It shows the words to type in the session if it is still open. For a closed client, it shows `campaign-seat --resume FILE`, which continues the seat's own session where it stopped, and `--launch`, which starts a fresh one. A client that closes while the table holds its wait gives one notice, that it closed; one that breaks its wait first and closes later gives two.

A resumed session starts idle in either client: type the line the launcher shows into its window. Each client keeps its session's identifier when it resumes, so the seat's tools join as the same session even if its old tool server never left the seat. To replace a session that cannot resume, hand the seat over again at the console with `/hand-over SEAT=CLIENT`.

When you leave the table, each waiting session is told to end its turn until it is asked back, rather than calling again; restarting the table from its store shows `campaign-seat --resume FILE` and `--launch FILE` for each client seat that stayed handed over.

While it runs, the table keeps your diagnostics of the seats' waits and calls beside its store, in `original-scene.waits.jsonl`. Only you can read the file. `target/debug/campaign-table --waits` reports them by client and seat: when each wait started and ended, what woke it, and every idle call, one a seat made with nothing to act on.

Words the table accepts from a seat, a PC's in character or the GM's narration, are play and never count as idle; a refused call, such as a choice on a stale decision, counts. Words a seat sends after it has had its say read `not said, as it had had its say`, and always count as idle, even when lines it had not seen were waiting for it: the call did nothing, and those lines were not its to answer yet.

In a prepared scene, a held wait that other seats' lines reached without waking it, because its seat had had its say, says how many reached it before it was woken or ended, and the report totals them for each seat under `Lines that reached a held wait without waking it`. Free play counts none of these, so its report leaves that line out; each wait there says how many new lines it was woken with.

When the scene ends, the table tells every seat that there is nothing more to wait for, so a call a seat makes after that with nothing new to see is the client not stopping rather than what waiting costs: the report counts it apart, under `Calls after the scene ended`. A seat's tool server leaving when its client ends is shown but is not a call of the model's, so it never counts.

The diagnostics hold no words of the fiction and no credential, though they can show that one PC told another something privately, or whispered to them. They show only the tool calls that reached the table, not a model turn that called no tool or what the provider metered.

For each seat, the report counts the waits woken after 30 minutes or more, the pause [AC-08](docs/foundation/acceptance.md) asks a pending decision to survive. The [long-wait run](docs/runbooks/long-wait.md) uses them for each client.

### Places in free play

In free play the GM names places, and says where each character is as the first beat opens and who goes where after that. Your console shows `Where you are:` with your character's place, `Who can hear you:` with whoever your character believes is there, and `Elsewhere:` with the other companions, of whom it shows nothing else. Each beat's opening names the place you are in. A beat may open with nothing told to you. The window shows the place under the scene's name and in each beat's rule, where it says `Nothing changes where you are.` when the beat opened with nothing new for you. The card of a companion who is not there is faded and says "elsewhere", and nothing more: when that seat's client drops, only the sitting panel names it, and brings it back.

Words aloud and the visible part of an attempt, `/attempt WHAT`, reach whoever is in the same place. `/tell NAME` whispers the words to one companion, who must be there: they and the GM hear them, and anyone else there is told only who whispers to whom. What one player told another before whispers reads as it did, "privately to" them. The hidden part of an attempt, `/hidden WHAT`, reaches the GM alone, and nobody else is told that there was one. An attempt has either part or both.

The GM says when a character does not notice somebody who hides, comes or slips away. A companion in hiding shows as elsewhere to whoever has not noticed them, also to whoever comes in later, until somebody who does not hide is there and everyone there has noticed them, or they speak aloud or go to another place. One who comes openly and is missed by somebody there shows as elsewhere to them alone: whoever comes in later sees them. Their own player is shown nothing of that. One who slipped away still shows as there, and a whisper to them is answered like any other, but only the GM hears it. Nothing tells your character that they are mistaken, nor, when they hide, who has noticed them. The visible part of an attempt reaches only those who know that its character is there. When your character believes they are alone, an attempt goes to the GM alone, who is told if somebody is there after all.

A detail that not everyone beside your character notices stands after `Only you notice this`, or names who else there does. While your character hides it stands after `Not everyone here notices this`, whoever else does. What carries from another place stands after `heard from` and where. What the GM tells of an outcome stands under `What follows NAME's attempt:`; a passage after an empty line there is no part of it.

In the window, a broken outline stands around what does not reach everyone there: a detail that only you notice or that only some do, a whisper to you, the hidden part of your attempt, and what passes between you and the GM. An answer that does not stand right under its question repeats it after `You asked:`. A mark of waves stands before what carries from another place. A line across the conversation parts an outcome from a passage that is no part of it. Your journal labels each of these the same way when you keep it.

A table from before places opens as it was: everyone is together in no named place until the GM opens the next beat, which says where each character is.

### Read the whole scene once it has ended

The window shows only what your character perceives, also after the scene. To read all of it, end the scene, then ask in any terminal, with the window open or closed:

```sh
target/debug/campaign --transcript        # the table you opened last
target/debug/campaign mill --transcript   # that table
```

It writes one Markdown document beside the table's store, `mill.transcript.md` for that table, prints where it is, and takes the place of an earlier one. Only you can read the file, and no seat is given it or told where it is.

**It shows everything your character missed**, also what a later scene may turn on: whispers, the hidden parts of attempts, everyone's questions to the GM, and who hid, slipped away or was noticed. It goes beat by beat and place by place, and a passage that did not reach everyone in its place says who perceived it. A passage told to characters in two places stands in both. The GM's preparation, what each character knew at the start, who played whom and your journal are not in it. A scene from before places is written without them, with who was told each passage.

While the scene goes on, also one you only left for now, the command refuses and writes nothing. The table's store stays as it is.

### Free play's report

`target/debug/campaign-table --free-play --beats` prints your report of a table of free play, beat by beat: its whole record, whispers and questions to the GM among them, each PC's questions, the attempts in the order declared, saying which have a hidden part, with their clarifications, checks, dice and withdrawals, and from the diagnostics, what woke each seat in each beat, any seat that waited while it owed a response, any PC that waited for the answer to its own question while its say was owed, and each refusal a seat met. It is yours alone, reaches no seat and changes nothing at the table. The [free play sitting runbook](docs/runbooks/free-play-sitting.md) plays the public scene with both clients and reads it.

In the report, each beat's opening names the places and who is in each; what was told, said or attempted in a place stands after its name in brackets, a passage for some characters alone names them, one that carries from another place says where it is heard from, a whisper names the companion it is to, with a line after it that names whoever could see the two whisper, and `goes to` stands where the GM had somebody go. `hides`, `unnoticed by` and `notices` say who hid, who slipped away or came unseen, and who noticed. One who came in secret `goes to` the place and then `hides` there. An attempt that somebody there was not shown names them, and a whisper to a companion who had gone says so.

## Sit at the window with one command

`campaign` starts a whole sitting: the table, then your window, then every other seat's client, each through the launcher with all its checks, in a tmux window of the table's own server. Build both packages, have tmux installed, and record each client's checks as under [Play a seat with Claude Code or Codex](#play-a-seat-with-claude-code-or-codex). Set a table up once, naming it, its scene, the character you play and the client of every other seat:

```sh
cargo build --locked -p campaign-table -p campaign-window
target/debug/campaign --set-up mill --free-play --play ilse --hand-over gm=claude --hand-over garrow=claude --hand-over maren=codex
target/debug/campaign                # the table you opened last
target/debug/campaign mill           # that table
```

`--rehearsal SITUATION` in place of `--free-play` sets up a private rehearsal you [prepared at the table's store](#rehearse-with-your-own-party); the window shows free play only. The table is kept in `$XDG_DATA_HOME/campaign-unfolded/NAME.sqlite` unless you give `--store PATH`. The tables you set up are remembered beside it in `tables.json`, which only you can read and which holds no credential and nothing of the fiction; who plays each seat stays in the table's store.

Before it opens anything, `campaign` checks, in this order: that `tables.json` can be read; that a rehearsal's situation and archive are the ones it was prepared from; that no table already runs at the store; that `campaign-seat` and the window's program are built; that tmux runs; that `DISPLAY` names a display, whose socket is there when it is this machine's; that the store opens; and that each client that will play is ready, by the readiness check of `campaign-table --readiness`. The launcher makes that last check again as it starts each seat. The first check that fails says what failed and what to do, and nothing has started: no table, window, session or tmux server.

The window opens first and takes your draft at once. The terminal says when each client starts, whether each seat's inspection after its first call passed, and, to you alone, when a client ends or a session stops waiting. `tmux -L … attach`, which it prints, shows the clients' windows. A failed inspection stops the sitting. The terminal names the `--inspect` command that shows its report, every seat's client is closed at once, and every session's held wait is answered as when a table closes, so no seat learns why. The window stays open with the scene: it says that the sitting has stopped and that the terminal holds the report, and names no seat's passage. Read on, then close the window to leave as below. Read the report before you start that table again.

Your journal stands at the left of the conversation, and nobody else at the table ever sees it. Drag over words in the conversation and press Keep these words, or point at an entry and press Keep to keep it whole. Ctrl+N starts a note of your own, and each note is saved as you write it. In a window too narrow for them, the journal and the panel fold away: Ctrl+B opens the journal, and the rail's This sitting button the panel. A journal you are in as it folds stands open over the conversation. The window opens full screen, and F11 changes it to a maximized window and back.

The terminal also takes the console's commands for changing who plays a seat. `/hand-over SEAT=claude` or `=codex` checks that the client is ready, as the launcher would, and refuses a client that is not, leaving the present one playing; otherwise it closes the seat's old client and starts a fresh session for its new controller, which finds the seat's open work.

`/take-back SEAT` closes the seat's client, and nobody plays it until you sit there or hand it over again.

`/sit SEAT` plays another of your seats at the window: the window closes and opens again for that character, with its own drafts, journal and reading position, and the sitting goes on. The next `campaign` opens that character.

Hand over the seat you play, and the window says it no longer plays it; closing it then leaves the sitting, and the next `campaign` opens the first character you still hold. With none, it starts nothing and names the command that takes a seat back: `campaign --take-back SEAT`, or `campaign NAME --take-back SEAT` for a named table, takes a seat you handed over back while no sitting of the table runs, and starts nothing. A seat you took back and play nowhere opens with nobody playing it, and the terminal says how to sit there or hand it over.

`/stop` ends the scene for everyone.

To leave for now, press Leave for now in the window's panel, or close the window. Ctrl-C in the terminal, closing the terminal or the window failing does the same. Every held wait is answered as when a table closes, and no seat is told that you left; then the window and every client close as `scripts/seat-windows close` closes them, the table stops, and the terminal says what was kept: the scene as it stands, mid-beat included, your drafts, your journal and where you stopped reading. In a beat it adds what your own character owes, such as a say, and nothing of how far the others have come. Run `campaign` again to go on.

To end the scene, press End the scene in the window's panel and confirm, or type `/stop` in the terminal. The table records the end and tells every waiting seat. Each seat's client is closed once its session has read the ending: once the table has answered one of its waits with it and the client is back at its prompt, its screen still for a second, so that a model is not interrupted as it reads; at once for a seat that is not at the table, because its client ended, stopped waiting or never called; and after 60 seconds for one that never reads it or never comes back to its prompt. The window stays open with the conversation and your journal, so you can read on and keep notes; "Close the window" then ends the command, and nothing of the table runs. A table whose scene has ended opens with `campaign` for reading, with your journal: it starts no client and checks none.

Coming back, each seat is opened for whoever controls it now, as its store says, even if you handed it over since. A seat whose client has played under that controller continues its own session, and is asked to return to the table. One whose client ends before it calls the table gets one fresh session, which the table brings up to date.

That is what a client that cannot continue its session is expected to do, but only stand-in clients have been seen doing it: Claude Code 2.1.356 holds words for a folder with no conversation to continue, and Codex 0.179.0's source starts a fresh conversation there instead of ending.

In the [first live run of a sitting with both clients](https://github.com/joeloverbeck/campaign-unfolded/issues/117), by [its runbook](docs/runbooks/window-sitting.md), on 2026-12-21, every real client went on with its own session when the sitting was left and opened again, and so did one of each kind that was ended and brought back.

A client that stays open without calling the table, as at a usage limit, is never replaced: the terminal says how to look at it. Nothing is retried by itself.

If the command itself was killed, its window ends with it, and the next start closes the clients it left on the table's own tmux server before it goes on; no other tmux server is touched.

`scripts/seat-windows` now runs the same code through `target/debug/campaign --seat-windows`, so it needs the `campaign` program built. The sitting's tests, `cargo test -p campaign-window --test sitting`, play stand-in clients through the real bridge and fail without tmux or a GPU; the local workspace check runs them.

## Rehearse with your own party

A private rehearsal plays your own PCs, from your party archive and a situation file written privately, at a table of its own. A situation in free play's form, which gives the GM's preparation in place of decisions, is played at the window with the one command. Prepare it at the store the table's name gives, then set the table up:

```sh
target/debug/campaign-table --prepare-rehearsal SITUATION --store ~/.local/share/campaign-unfolded/NAME.sqlite
target/debug/campaign --set-up NAME --rehearsal SITUATION --play SEAT --hand-over SEAT=claude ...
```

Without `--store`, `--prepare-rehearsal` prepares another store, `rehearsal.sqlite`, and `campaign` refuses the table and names the command to run. The [free play rehearsal runbook](docs/runbooks/free-play-rehearsal.md) gives a whole sitting, from the situation file to the checks after it, and the repository's public sample in `table/tests/free-play-rehearsal` shows the whole form, with a second situation, `apart.json`, that starts with the party in two places.

A situation that moves by prepared decisions is played at the console, by the [private rehearsal runbook](docs/runbooks/private-rehearsal.md):

```sh
target/debug/campaign-table --prepare-rehearsal SITUATION
target/debug/campaign-table --rehearsal SITUATION --seat SEAT --hand-over SEAT=claude ...
```

In either form, preparation checks the situation against the archive and records the SHA-256 of both privately. It reads the archive whole to identify it, but leaves the documents of its `gm` folder unpacked, and no seat is given any of them. The rehearsal plays only the archive copy and the situation file it was prepared from; without the archive, the rehearsal does not start and the original scene still plays. Each PC's controller is given, before its first decision and after every hand-over, the common history the situation names and, from that PC's own dossier, its quick guide, sheet, relationships, voice direction and chosen speech samples, marked as illustrations rather than events. It can read more of its own dossier, never another PC's. The GM is given the common history and the situation's preparation.

In free play's form the situation can also say what each PC senses beyond the ordinary, or short of it, such as seeing in the dark. The GM's seat alone is given that, to judge what each of them perceives, and is told where nothing is written. The session that prepares a sitting writes it from your dossiers, and you read and correct it beforehand. Preparation says for how many PCs it is written and quotes none of it.

The rehearsal keeps its own history, apart from the original scene's, and a store keeps the history of one preparation alone: the runbook gives each run a store of its own.

On a rehearsal seat's launch file, `campaign-seat --inspect` also looks, word for word, for each passage of another PC's dossier and of the archive's `gm` folder in what the seat was told: each heading, paragraph, quotation, list or code block of eight words or more, its words in the archive's order whatever their case, punctuation or line breaks, and, in a passage not found whole, each sentence and list item of eight words or more. What the situation says that each PC senses counts as given to the GM's seat, in a dossier's own words too.

A shorter passage, such as a heading, a label or a one-word reply, is too short to show where it came from, so it is not looked for, and the report says how many were not. A shorter sentence or list item, or part of a sentence such as a clause, is found only within its whole passage, and is not counted. A passage retold in other words is not found either.

`--inspect` is the only command that unpacks the `gm` folder. It names seats by position, and passages and lines of the seat's record instead of quoting the party's words, and exits with an error when a passage it looked for reached the seat other than from one who knew it.

## Preparation and checks

Use the [party archive inventory](docs/foundation/private-data.md#inspecting-a-private-party-archive) for a spoiler-free readback of an owner-supplied ZIP. Its regression tests run on invented documents with `cargo test --locked --manifest-path tools/party-readback/Cargo.toml`.

Run `scripts/check-workspace` to check the docs and the Rust workspace. It needs ShellCheck on your path, and runs it on every file under `scripts/` and on the tests' stand-in seat, beside `scripts/check-docs`, formatting, Clippy and the tests. Its last line names the commit it began on and how many files were uncommitted, and the line before it how long each step took. It also confirms that every unfolded-tabletop package comes from one revision, that the lockfile holds the window's Bevy at one version and one wgpu with unfolded-tabletop's `wgpu-hal`, and that the table's package reaches no Bevy.

Run `scripts/real-window` to see, in the real window on an X11 display, that an idle window shows a new entry by itself. A scripted seat speaks at a running table while the window receives no input, and the window's pixels, read through unfolded-tabletop's window reader, must show the say within 10 seconds. Its control, the same run with the window's waker turned off, must not show the say in that time, and must show it once the window is exposed.

It then types into the window with real keys, which xdotool sends through the X server: a pass chosen with Tab and Space, then two lines of words with Enter between them, which must send nothing though the say is ready, and Ctrl+Enter, after which Garrow's seat must hear the say as it was typed. It also pastes more lines into a note than the journal can show, and the line with the caret must be whole in sight. And it types on in a note as the next beat opens and as the theme, the text size and the window's size change, and the note must hold every key.

It runs the window as an X11 client on an isolated display that Xvfb serves, so no window opens on your screen, and says so in plain words when no X11 display is available or xdotool is not installed.

Hosted CI does not run it. `scripts/check-workspace` runs it when the branch changes the window against `origin/main`.

Run `scripts/check-docs` with Lychee 0.24.2 on your path to check local links and heading anchors in the project's Markdown. It also searches the glossary's entries for the words the glossary avoids, and the files under `art/` for the path of a home directory. It fails on a line of over 1,000 characters, and on a path under `docs/` or `art/` that code names and that does not exist. `scripts/check-workspace` runs it before any build, and CI installs the pinned Linux release and runs the same command. The inventory's tests and both scripts run without private inputs.

## Licensing and upstream material

Original repository material uses the [MIT license](LICENSE). The constitution is adopted from [principles-for-repos, revision 2026-11-28.1](https://github.com/joeloverbeck/principles-for-repos/tree/d46a230a7b0da7519df20d6c8b56e4942c4be2ca/docs/principles), using its [upstream MIT option](https://github.com/joeloverbeck/principles-for-repos/blob/94ec814baf5f97e2263f54ccd32d43abb4715220/LICENSE-MIT). Game titles identify the intended private play material. Rights and provenance for each game component are assessed separately at G0.

The engineering and productivity skills in `.claude/skills/` come from [Matt Pocock's skills at de544d8](https://github.com/mattpocock/skills/tree/de544d8daf3a6da0c6e55fee8b0c136bef0b1b8e/skills) with their [upstream MIT notice](LICENSE-mattpocock-skills). Codex discovers the same files through `.agents/skills`.

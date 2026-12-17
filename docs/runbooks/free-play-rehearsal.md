# Live run: rehearse the four authored PCs at the window

This is the owner's procedure for [ticket #56](https://github.com/joeloverbeck/campaign-unfolded/issues/56), step 2 of the proof of [free play at a table you can read](https://github.com/joeloverbeck/campaign-unfolded/issues/40): your four PCs in a new situation of free play, you at the window as one of them, and agent seats as the GM and the other three, with both clients among them. Run it only under your activation of that step, since every agent seat's turn spends your subscription.

| | |
| --- | --- |
| **Decision** | Whether free play at the window is how you want to play: reading, keeping your place, speaking, asking and rolling, with companions who wait as they wait for each other. Closing #56 is your acceptance. |
| **Why live** | The tests play a public sample of the situation with scripted seats and show what each seat is given: the GM the framing, the common history and its preparation, each PC the common history and its own parts of its dossier, and no seat another PC's dossier, the archive's `gm` folder or the expedition's opening. Only you, playing an adventurer you wrote, can judge whether free play at the window is how you want to play. |
| **Burden** | Your ceiling: one live session of about three hours. A rerun after a repair is a new activation. |
| **Stop** | Stop at the first of [what stops the run](#what-stops-the-run): a refused preparation, a client that is not ready, anything of another seat's dossier or of the archive's `gm` folder in a seat's context, the expedition's opening anywhere, or anything that would charge beyond the plan. Record privately what happened and how far the run got. |

The rehearsal has its own history, at a store of its own. The expedition's authored opening stays unused, and no rehearsal event reaches campaign history. Keep everything below outside the checkout: the archive, the situation file, the table's data folder, the clients' conversations and your record. The table refuses an archive, situation or rehearsal store inside the checkout it was built from.

## Before you start

1. The rest of #56 that comes before you sit down is done: the pictures of the running window in both themes stand beside the studies, and every row of spec #40's testing table passes in the workspace check.
2. `cargo build --locked -p campaign-table -p campaign-window`, from the checkout's head. The window program, `target/debug/campaign-window`, must lie beside the table's, where `/window` looks for it.
3. `command claude --version` and `command codex --version` give the versions the table admits, its pins in `PINNED` (`table/src/admission.rs`). A client past its pin is not ready: [move its pin](../agents/clients.md#moving-a-pin) first, pull the merged move and start again from step 2.
4. `scripts/check-clients claude`, then `scripts/check-clients codex`. Each records its check only when it passes against a stand-in model, spending no quota.
5. You check each account: Claude's extra usage at claude.ai, Settings > Usage, kept off; Codex credits at chatgpt.com, Settings > Usage, with a zero balance and automatic reload off. Then `target/debug/campaign-table --confirm-no-extra-usage claude` and `--confirm-no-extra-usage codex`. Run `/usage` in your own Claude Code and accept the share of the weekly limit that remains: development agents and Claude Code seats share one weekly limit.
6. `target/debug/campaign-table --readiness`. Both clients must be ready. Keep its output for your record.

Claude Code seats share one client home, as [your decision of 2026-12-13](https://github.com/joeloverbeck/campaign-unfolded/issues/17#issuecomment-7678033281) kept it for G1's rehearsal: a Claude Code seat's client process can reach other seats' transcripts in that home, and only its tool list keeps the model from them. Type nothing into a seat's window except the line the launcher shows.

## Prepare privately

1. Run the [party archive inventory](../foundation/private-data.md#inspecting-a-private-party-archive) on the archive you designate. It must pass.
2. Write the situation file in free play's form, for example `~/.local/share/campaign-unfolded/rehearsal/free-play.json`, and make it readable only by you with `chmod 600`. Choose a new situation the speech samples leave unanswered. Its shape, with placeholders:

   ```json
   {
     "id": "SHORT-ID",
     "title": "TITLE",
     "archive": "/path/to/party.zip",
     "framing": "What the GM sets before the party.",
     "common": ["SHARED-DOCUMENT.md"],
     "pcs": [
       {
         "seat": "pc1",
         "name": "FULL NAME",
         "dossier": "DOSSIER.md",
         "quick_guide": "SECTION TITLE",
         "sheet": "Character sheet",
         "relationships": "SECTION TITLE",
         "voice": "SECTION TITLE",
         "samples": ["SAMPLE TITLE"]
       }
     ],
     "preparation": [
       "What a non-player character wants, and what they will and will not say.",
       "What is true that the party does not know yet.",
       "What is uncertain and worth attempting."
     ],
     "secrets": [{"holder": "gm", "fact": "What the GM alone knows."}]
   }
   ```

   - `archive`, `common`, `pcs` and `secrets` are as G1's rehearsal reads them, in the [private rehearsal runbook](private-rehearsal.md#prepare-privately). `common` names the documents of the archive's `shared` folder every seat is given: leave out anything belonging to the expedition, such as its opening. The table refuses an empty `common`. When the only shared document ends by pointing at where the expedition's opening begins, name it anyway, and set the framing's time apart from that moment. Every seat then sees that pointer, as in G1's rehearsal, so say so at activation for the owner to accept. `pcs` lists every dossier of the archive's `players` folder once, and names the sections and speech samples each PC's seat is given.
   - `preparation` is the GM's, in place of G1's `first` and `steps`. It holds no decisions: the GM opens each beat from these notes, and each PC says what they attempt. The table refuses a situation that gives both decisions and a preparation, or neither, and a preparation with no note or a blank one.
   - Keep the expedition's opening out of the framing, the preparation and the secrets too.

   The GM's seat is given the framing, the common history, the preparation and the GM's secrets, and never a PC's dossier or anything of the archive's `gm` folder. Each PC's seat is given the common history and, from its own dossier alone, the sections and samples the situation names, the samples marked as illustrations; it reads the rest of its own dossier when it asks.

   The repository's public sample, [`table/tests/free-play-rehearsal/situation.json`](../../table/tests/free-play-rehearsal/situation.json), is a whole situation in this form for the public scene's three stand-in characters, with its invented archive's documents in the `party` folder beside it. The tests pack it outside the checkout, prepare it and play a beat of it with scripted seats.
3. Prepare the rehearsal at a store of its own, in the table's data folder, where the clients' sign-ins are:

   ```sh
   data=~/.local/share/campaign-unfolded
   SITUATION=~/.local/share/campaign-unfolded/rehearsal/free-play.json
   target/debug/campaign-table --prepare-rehearsal "$SITUATION" --store "$data/free-play-rehearsal.sqlite"
   ```

   It checks the situation against the archive and says `The rehearsal is prepared for free play:` with counts of the PCs, common-history documents, speech samples and notes of the GM's preparation. It shows no title, heading or passage of either file. It prints the archive's SHA-256 and records it privately, with the situation file's, in `free-play-rehearsal.prepared.json` beside the store. Fix any refusal in the situation file and prepare again.

The rehearsal plays only the archive copy and the situation file it was prepared from: a missing archive blocks it, and a changed archive or situation asks for a new preparation. A store keeps the history of one preparation, so after a change prepare at a fresh store, such as `free-play-rehearsal-2.sqlite`, as the table tells you.

## What stops the run

Stop at the first of these, at any point of the run, and record privately what happened and how far the run got.

- **A refused preparation.** `--prepare-rehearsal` refuses a situation it cannot play, and `--rehearsal` refuses a missing archive, or an archive or situation changed since preparation. A refusal names positions, counts and paths, never the party's words. Fix what the situation file can fix and prepare again. A refusal you cannot fix there stops the run.
- **A client that is not ready.** `--readiness` reports a client not ready, the table or the launcher refuses a client, or a client asks to sign in or to update during the run.
- **Anything of another seat's dossier, or of the archive's `gm` folder, in a seat's context.** Once each seat's session has first called the table, `scripts/seat-windows` runs `target/debug/campaign-seat --inspect FILE` on that seat's launch file and prints one line for the seat: whether the inspection after its first call passed. A failed one says to stop the run, and how to read its report. After the run, inspect each seat again yourself, with the same command on the launch file the table showed when it handed the seat over. It fails when a passage of another PC's dossier or of the `gm` folder reached the seat other than from one who knew it, and names its position, never its words. It looks only for passages of eight words or more, word for word, so a retelling in other words is not found: stop as well when you read one.
- **The expedition's opening anywhere:** in the situation file, in what a seat says or is told, at the window or in the record. No seat is given the archive's `gm` folder, or any shared document `common` does not name. The inspection finds a passage of the `gm` folder, but not one of the `shared` folder, and only you can recognise the opening retold.
- **Anything that would charge beyond the plan:** extra usage turned on, a credit balance or automatic reload, or a client that offers to charge to go on. A warning that offers credits or extra usage is not a failure while extra usage is off: decline it, record when it appeared and what it offered, and go on.

## Open the window and stop

Run every command from the shell you ran the checks from, with `data` and `SITUATION` set as in preparation.

1. **Start the rehearsal's table** at the store you prepared, playing your PC at the console and handing the GM and the other three PCs to agent sessions, both clients among them. In free play the console does not play the GM, so its seat must be handed over. Here you play `pc1`:

   ```sh
   S="$data/free-play-rehearsal.sqlite"
   target/debug/campaign-table --rehearsal "$SITUATION" --store "$S" --seat pc1 \
     --hand-over gm=claude --hand-over pc2=codex --hand-over pc3=claude --hand-over pc4=codex
   ```

2. **Start the sessions.** In another terminal, `scripts/seat-windows open --store "$S"`. It starts each seat's session in a tmux window and types each Claude Code seat's opening line once the seat is ready. Type nothing else into a seat's window. Once each session has first called the table, it inspects the seat and prints whether the inspection passed, as [what stops the run](#what-stops-the-run) says. Stop the run at a failed one.
3. **Open the window.** When the console shows `Beat 1 opens.`, type `/window`. The console writes a launch file beside the store, `free-play-rehearsal.window`, readable only by you. It says where the table listens, which seat the window plays, the credential the window joins with, where the table's data folder is, your drafts (`free-play-rehearsal.drafts`) and your reading position (`free-play-rehearsal.reading`). The console then starts `target/debug/campaign-window --launch` with that file, and keeps what the window prints in `free-play-rehearsal.window.log`. If the window program is not built, the console says how to build it and shows the command that opens the window by hand.
4. **The window holds your PC once it joins.** The console says `You play NAME in the window now. Close the window to play here.` From then on it refuses a say, a question, an answer, a roll, a withdrawal and `/dossier`, so read your dossier before you open the window, or close the window to read it. Until the window joins, the console still plays your PC. Launching seats, handing them over and taking them back stay at the console while the window plays: `/seats`, `/hand-over`, `/take-back`, `/stop` and `/quit` all work there, and some of them end the hold, as the table below says.
5. **Play in the window.** It opens full screen, and F11 changes it to a maximized window and back. Your reading position and drafts are kept beside the store. Your theme, text size and full screen are kept once for every table, in Campaign's private data folder (`campaign-unfolded` under `$XDG_DATA_HOME`, or `~/.local/share`), so closing the window loses nothing.

**What ends the hold.** Each of these ends it. A window left open then says why the hold ended, and the table refuses whatever it sends.

| You | The window says | Then |
| --- | --- | --- |
| Close the window | Nothing: its process has ended. | The console says `The window no longer plays NAME: you play NAME here again.` |
| Type `/window` again | `Another window was opened: this one no longer plays NAME.` | The new window plays your PC once it joins. |
| `/sit SEAT` at the console, your own PC's seat too, or `/take-back` of a PC's seat | `You sat at the console: this window no longer plays NAME.` | The console plays that seat. |
| Hand your PC's seat over | `NAME's seat was handed over: this window no longer plays it.` | The new controller plays it. |
| `/quit` at the console, typed twice in a row while seats are handed over and the scene is open | `The table has closed.` | Nothing more happens at the table. |

A launch file joins only while its offer stands. After the window closes or another is opened, the old launch file joins nothing, so type `/window` again. Opening the same launch file a second time while its window holds your PC joins again, and the earlier window no longer plays the seat.

**Stop.** Type `/stop` at the console at your ceiling of about three hours, or at the first of [what stops the run](#what-stops-the-run), even in the middle of a beat. Only you end the scene. The table tells every seat that the scene has ended, and the window says `The scene has ended.` Give each session a minute to read it. Then run `scripts/seat-windows close --store "$S"`, close the window, and `/quit` the table. Inspect each seat's launch file again.

Once the scene has ended, or while no seat is handed over, `/quit` leaves at once. Before `/stop`, while any seat is handed over, the first `/quit` leaves nothing. The console says that quitting leaves the scene where it is and the seats' sessions open, waiting for the table, as #56's rehearsal of 2026-12-16 left four open. It says that `/stop` ends the scene for the party, and that `/quit` again leaves now. Only a second `/quit` in a row leaves; any other line between them means the next `/quit` says this again. A table run again on the same store finds the scene where it was.

**Record privately.** Keep your record outside the checkout, readable only by you, for example `~/.local/share/campaign-unfolded/free-play-rehearsal-record.md`. It holds:

- the date and the table's commit (`git rev-parse HEAD`);
- each client's version, model and effort from `--readiness`, and the archive's SHA-256 from the preparation;
- each client's version again after the run (`command claude --version`, `command codex --version`): a client can update itself during the run without asking;
- each seat's inspection results;
- anything that stopped the run;
- your judgement.

`target/debug/campaign-table --waits --store "$S"` shows what woke each seat. After the run, check that `sha256sum` of the archive still gives the prepared digest. Closing #56 is your acceptance.

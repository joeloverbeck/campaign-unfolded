# Live run: rehearse the four authored PCs at the window

This is the owner's procedure for [ticket #56](https://github.com/joeloverbeck/campaign-unfolded/issues/56), step 2 of the proof of [free play at a table you can read](https://github.com/joeloverbeck/campaign-unfolded/issues/40): your four PCs in a new situation of free play, you at the window as one of them, and agent seats as the GM and the other three, with both clients among them. Run it only under your activation of that step, since every agent seat's turn spends your subscription.

| | |
| --- | --- |
| **Decision** | Whether free play at the window is how you want to play: reading, keeping your place, speaking, asking and rolling, with companions who wait as they wait for each other. Closing #56 is your acceptance. |
| **Why live** | The tests play a public sample of the situation with scripted seats and show what each seat is given: the GM the framing, the common history and its preparation, each PC the common history and its own parts of its dossier, and no seat another PC's dossier, the archive's `gm` folder or the expedition's opening. Only you, playing an adventurer you wrote, can judge whether free play at the window is how you want to play. |
| **Burden** | Your ceiling: one live session of about three hours, preparation included. A rerun after a repair is a new activation. |
| **Stop** | Stop at the first of [what stops the run](#what-stops-the-run): a refused preparation, a client that is not ready, anything of another seat's dossier or of the archive's `gm` folder in a seat's context, the expedition's opening anywhere, or anything that would charge beyond the plan. Record privately what happened and how far the run got. |

The rehearsal has its own history, at a store of its own. The expedition's authored opening stays unused, and no rehearsal event reaches campaign history. Keep everything below outside the checkout: the archive, the situation file, the table's data folder, the clients' conversations and your record. The table refuses an archive, situation or rehearsal store inside the checkout it was built from.

## Before you start

1. The rest of #56 that comes before you sit down is done: the pictures of the running window in both themes stand beside the studies, and every row of spec #40's testing table passes in the workspace check.
2. `cargo build --locked -p campaign-table`, from the checkout's head.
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

   - `archive`, `common`, `pcs` and `secrets` are as G1's rehearsal reads them, in the [private rehearsal runbook](private-rehearsal.md#prepare-privately). `common` names the documents of the archive's `shared` folder every seat is given: leave out anything belonging to the expedition, such as its opening. `pcs` lists every dossier of the archive's `players` folder once, and names the sections and speech samples each PC's seat is given.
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

- **A refused preparation.** `--prepare-rehearsal` refuses a situation it cannot play, and `--rehearsal` refuses an archive or situation changed since preparation. A refusal names positions, counts and paths, never the party's words. Fix what the situation file can fix and prepare again at a fresh store. A refusal you cannot fix there stops the run.
- **A client that is not ready.** `--readiness` reports a client not ready, the table refuses to hand a seat to a client, or a client asks to sign in or to update during the run.
- **Anything of another seat's dossier, or of the archive's `gm` folder, in a seat's context.** Once each seat's session has first called the table, and again after the run, run `target/debug/campaign-seat --inspect FILE` on that seat's launch file, the one the table showed when it handed the seat over. It fails when a passage of another PC's dossier or of the `gm` folder reached the seat other than from one who knew it, and names its position, never its words. It looks only for passages of eight words or more, word for word, so a retelling in other words is not found: stop as well when you read one.
- **The expedition's opening anywhere:** in the situation file, in what a seat says or is told, at the window or in the record. No seat is given the archive's `gm` folder, or any shared document `common` does not name. The inspection finds a passage of the `gm` folder, but not one of the `shared` folder, and only you can recognise the opening retold.
- **Anything that would charge beyond the plan:** extra usage turned on, a credit balance or automatic reload, or a client that offers to charge to go on. A warning that offers credits or extra usage is not a failure while extra usage is off: decline it, record when it appeared and what it offered, and go on.

## Open the window and stop

> **To be written.** The window's tickets, [#49](https://github.com/joeloverbeck/campaign-unfolded/issues/49) to [#55](https://github.com/joeloverbeck/campaign-unfolded/issues/55), are still being built. This section will say how to start the table of the rehearsal with the agent seats handed over, open the window for your PC, play, stop, and keep your record privately. Until it is written, the live rehearsal does not start.

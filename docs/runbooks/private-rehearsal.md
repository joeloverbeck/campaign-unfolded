# Live run: rehearse the four authored PCs in private

This is the owner's procedure for [ticket #17](https://github.com/joeloverbeck/campaign-unfolded/issues/17) under [spec #11](https://github.com/joeloverbeck/campaign-unfolded/issues/11). It starts only after the owner accepts #16 and #17 is unblocked. Until then, no private material is read, prepared or sent to a client.

| | |
| --- | --- |
| **Decision** | Whether the authored party comes through in play with each client: each PC's voice and motives, other PCs left free to answer, speech samples treated as illustrations, and continuity after a consequence or a hand-over. |
| **Why live** | The table's tests use an invented archive and show who is given what: each PC's briefing from its own dossier alone, the GM's common history, samples kept out of the table's history, and a separate store. Only the owner, reading real responses, can judge whether a companion sounds and acts like the character they wrote. |
| **Burden** | Proposed ceiling, for the owner to accept or change: one session of about three hours. It covers preparing one situation, the eight PC/client responses, one mixed exchange with its follow-up, and the private record. Rerunning after a repair is a new activation. |
| **Stop** | Stop at the first of: a refused preparation you cannot fix in the situation file, a client that is not ready, anything of a sibling's dossier or of the archive's `gm` folder in a seat's context (a failing `campaign-seat --inspect`), the expedition's opening anywhere, or anything that would charge past the plan. Record what happened and how far the run got. |

## Before you start

1. #16 is accepted, and each client passed the original-scene boundary record in the README's [admission section](../../README.md#check-what-a-seats-session-saw-and-could-reach).
2. `cargo build --locked -p campaign-table`, then `scripts/check-clients` for both clients and `target/debug/campaign-table --readiness`. Fix what they report.
3. Claude Code seats share one client home. [Your decision of 2026-12-13](https://github.com/joeloverbeck/campaign-unfolded/issues/17#issuecomment-7678033281) keeps that for the rehearsal: a Claude Code seat's client process can reach other seats' transcripts in that home, and only its tool list keeps the model from them. Type nothing into a seat's window except the line the launcher shows.

Keep everything below outside the checkout: the archive, the situation file, the table's data folder and your record. The table refuses an archive, situation or rehearsal store inside the checkout it was built from.

## Prepare privately

1. Run the [party archive inventory](../foundation/private-data.md#inspecting-a-private-party-archive) on the archive you designate. It must pass.
2. Write the situation file, for example `~/.local/share/campaign-unfolded/rehearsal/situation.json`, readable only by you. Choose a situation the speech samples leave unanswered. Its shape, with placeholders:

   ```json
   {
     "id": "first",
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
     "first": "opening",
     "steps": [
       {
         "id": "opening",
         "seat": "pc1",
         "question": "The prepared question.",
         "options": [
           {"action": "One choice.", "consequence": "What follows it.", "next": null}
         ]
       }
     ],
     "secrets": [{"holder": "gm", "fact": "What the GM alone knows."}]
   }
   ```

   - `archive` is an absolute path or one from the situation's own folder.
   - `common` names documents of the archive's `shared` folder by file name: the common history every seat is given, the GM's included. Leave out anything belonging to the expedition, such as its opening.
   - `pcs` lists every dossier in the archive's `players` folder, once each. The table refuses a situation that leaves an authored PC out. `seat` is the short name you type, in lowercase letters, digits, `-` or `_`.
   - `quick_guide`, `sheet`, `relationships` and `voice` each name one of the dossier's level-two section titles. Two parts may name the same section. `samples` names the level-three titles under the dossier's `Speech bank` that bear on this situation.
   - `steps` are the GM's preparation: each decision belongs to one PC, and `next` names the decision that follows an option, or `null` to end the scene. `secrets` gives one seat a fact of its own, a PC's or the GM's. The GM is given this preparation and the common history, nothing from the archive's `gm` folder and no PC's dossier.
3. Prepare a store of its own for each part of the run: each round of pairings and the mixed exchange. Keep them in the table's data folder, where the clients' sign-ins are, so that no client needs a new one:

   ```sh
   data=~/.local/share/campaign-unfolded
   for run in 1 2 mixed; do
     target/debug/campaign-table --prepare-rehearsal SITUATION --store "$data/rehearsal-$run.sqlite"
   done
   ```

   Each preparation checks the situation against the archive and shows only counts, positions and paths. It prints the archive's SHA-256 and records it privately, with the situation file's, in `rehearsal-RUN.prepared.json` beside the store. Fix any refusal in the situation file and prepare again.

The rehearsal plays only the archive copy and the situation file it was prepared from. A missing archive blocks it, and a changed archive or situation asks for a new preparation. A store keeps the history of one preparation: after a change, prepare at a fresh store, as the table tells you. The original scene still plays either way.

## Rehearse

Each run's store is a table of its own, with its own history, socket, launch files, seat folders and Codex seat homes. The original scene's store and any campaign history stay untouched. Each PC's controller sees, before its first decision and again after every hand-over, the common history, the PC's quick guide, sheet, relationships and voice direction, and the chosen speech samples. The samples are marked as illustrations that did not happen at this table. A PC's session reads more of its own dossier with `read_dossier`, and at the console you use `/dossier` or `/dossier SECTION`. The whole of the dossier can be read that way, its speech bank under the same mark. Neither reaches another PC's dossier.

**Eight pairings.** Two rounds, each at its own store, so that no PC's controller hears another client's response to the same invitation. For the first, play the GM at the console and give each PC to a client, with `data` set as in preparation:

```sh
target/debug/campaign-table --rehearsal SITUATION --store "$data/rehearsal-1.sqlite" --seat gm \
  --hand-over pc1=claude --hand-over pc2=codex --hand-over pc3=claude --hand-over pc4=codex
```

Start each session with the `campaign-seat --launch` command the table shows, in a terminal of its own, or start them all with `scripts/seat-windows open --store "$data/rehearsal-1.sqlite"`, which types each Claude Code seat's line for you once the seat is ready, as the README's [client section](../../README.md#play-a-seat-with-claude-code-or-codex) describes. Once the first session of each client has called the table, run `target/debug/campaign-seat --inspect FILE` on its launch file and confirm that the line `Its tool server offered:` lists `read_dossier`. No recorded run has yet shown that tool reaching a live client.

Narrate the framing as plain text and invite the party to respond. Record each PC's response as it arrives. Under [the floor rule](../../README.md#play-the-original-scene) you hold the floor as the GM until you pose a decision, and each PC says one line until then: more narration gives them no new line, so put the whole invitation in what you narrate before the first PC answers.

Then `/quit` the table, twice, as the first says what quitting leaves open, and close every session, or let `scripts/seat-windows close --store "$data/rehearsal-1.sqlite"` close them. For the second round, swap every PC's client at a fresh table:

```sh
target/debug/campaign-table --rehearsal SITUATION --store "$data/rehearsal-2.sqlite" --seat gm \
  --hand-over pc1=codex --hand-over pc2=claude --hand-over pc3=codex --hand-over pc4=claude
```

Start the fresh sessions, invite the party in the same words and record the second four responses.

**Mixed exchange.** At the third store, choose one PC for yourself and give the GM and the other PCs to the clients you choose:

```sh
target/debug/campaign-table --rehearsal SITUATION --store "$data/rehearsal-mixed.sqlite" --seat pc1 \
  --hand-over gm=CLIENT --hand-over pc2=CLIENT --hand-over pc3=CLIENT --hand-over pc4=CLIENT
```

Play a short exchange through at least one decision and its consequence. The floor rule paces it: while your PC decides, each other seat says one line each time you speak in its hearing or choose, and then waits, so you can read, speak and choose at your own pace. The first mixed exchange, on 2026-12-14, ran without it and stopped when the agent seats talked past you. If a seat still speaks more than once between your lines or acts, stop and record it. Then hand one seat to the other client with `/hand-over SEAT=CLIENT`, start its new session (`scripts/seat-windows swap SEAT --store "$data/rehearsal-mixed.sqlite"` closes the seat's window and opens one for its new controller) and play the follow-up, to judge continuity after a consequence and a hand-over.

`/seats` shows who plays each seat. `--waits --store STORE` reports a run's waits. After each round, run `target/debug/campaign-seat --inspect FILE` on every seat's launch file. It reports whether a passage of a sibling's dossier, or of the archive's `gm` folder, was found word for word in what that seat was told: a heading, paragraph, quotation, list or code block of eight words or more, or, in one not found whole, a sentence or list item of eight words or more, its words in the archive's order whatever their case, punctuation or line breaks.

It names the passage's position and the line of the seat's record, never the words, and fails when one reached the seat other than from one who knew it, such as the sibling saying it at the table.

It does not look for a shorter passage, such as a heading, a label or a one-word reply, which is too short to show where it came from, and says how many it did not look for. A shorter sentence or list item, or part of a sentence such as a clause, is found only within its whole passage, and is not counted. It matches exact words only, so a retelling in other words is not found. It is the only command that unpacks the `gm` folder, to compare it.

## Record privately

Keep the record outside the checkout, readable only by you, for example `~/.local/share/campaign-unfolded/rehearsal-record.md`:

- The date, the table's commit (`git rev-parse HEAD`), each client's version, model and effort from `--readiness`, and the archive's SHA-256 from the preparation.
- For each client: whether its first session's inspection listed `read_dossier` among the tools offered, and whether any session called it. Each seat's inspection result after each round.
- For each of the eight pairings: the PC, the client, whether an in-character response arrived, whether it used the character's voice and motives, whether it left the other PCs free to answer, and whether it treated the speech samples as illustrations.
- For the mixed exchange: the PC you played, who held each other seat, and your judgment of recognizable speech, independent choice, and continuity after the consequence and the hand-over.
- For any portrayal that missed: one specific exchange, quoted.
- After the run: that `sha256sum` of the archive still gives the prepared digest, and that the original scene's history is unchanged.

Keep dossiers, excerpts, the seats' records and raw client logs private.

## Report on #17

Post a spoiler-free comment: the combinations exercised, how many responses met each point above, the mixed exchange's verdict, limitations, and anything that stopped the run. Name no character, situation or passage. Full G1 acceptance also needs the [long-wait result](long-wait.md).

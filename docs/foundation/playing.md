# From preparation to aftermath

## Playing a campaign

**Create and prepare.** The owner selects the installed ruleset and published adventure, supplies privately held sources, reviews a spoiler-free readiness report, and authors/imports the PCs. A preparation agent stages the adventure package; validation identifies missing rules, maps, references, or contradictions before play. The owner is not required to read secret material to fix routine preparation issues.

**Take seats.** The app displays GM/PC slots to the owner, generates per-seat launch instructions, and admits each authenticated session to exactly its assigned role. The owner chooses which PCs to control in the UI. Connections are tested before the opening scene is committed.

**Play naturally.** A player speaks, describes an intention, asks a question, or proposes a tactic. The GM clarifies uncertain intent, requests the appropriate check, and describes only an authorized outcome. The app supplies arithmetic, available resources, relevant rules, and position information without requiring the owner to write tool calls.

**Take time.** A player can deliberate indefinitely. The table can hold appropriate discussion, but no committed resolution bypasses a required response. Choosing a time-consuming fictional action still advances fictional time normally.

**Pause and resume.** Closing normally pauses and saves. On return, the app restores the pending decision and gives each reconnected seat an audience-filtered recap. A fresh agent can resume the same role without the old model conversation.

**Change controllers.** At an atomic action boundary, the owner takes or relinquishes a PC. The character's identity and history continue. Pending commands from the previous controller become invalid. Human-controlled seats receive the same fictional information and legal choices as agent-controlled seats.

**Watch.** With no human-controlled PC, the owner can observe all enacted player scenes by default, excluding unused GM preparation and unrevealed future secrets. The owner can instead follow a specific seat. Spectator visibility never expands what agent players receive. Viewing a private scene cannot later be “unseen” when taking over another PC.

**Finish and continue.** An adventure ends with consequences, surviving/deceased PCs, relationships, inventory, obligations, and unresolved matters recorded. A subsequent adventure imports that state. It does not reset the party or replace earned history with a new summary.

**Export.** The owner selects a perspective and accepted history, exports text/JSON records and an audio-binding manifest, and uses those stable IDs in another repository. No audio service is contacted by this application.

## Spatial state and the desktop experience

### Maps and positions

**SPACE-01:** The rules adapter defines appropriate spatial units and relationships: world/travel locations, rooms, zones, or exact positions. The core supports identifiable places and connections without assuming every game needs a grid.

**SPACE-02:** Record presence, connectivity, movement costs, exits, obstacles, relevant cover, visibility and reachability as required by the actual game. Enforce these in legal actions. A decorative map that disagrees with combat state is a defect.

**SPACE-03:** Each viewer receives only the map information legitimately revealed to that seat/character. Fog, hidden connections and unrevealed entities are filtered in the server, not merely hidden by the renderer. The player process must not receive the secret geometry and promise not to show it.

**SPACE-04:** GM-created locations receive stable IDs, valid connections and a validation report before they affect play. Moving or removing an established place must be a fictional event or an explicit correction.

### Interface requirements

**UI-01:** The main surface is readable conversation. Clearly distinguish GM narration, NPC speech, PC speech, action declarations, table talk, rule/check prompts and outcomes. Identity and channel cannot rely on color alone.

**UI-02:** Include a selected-character sheet; resources and conditions; pending decisions; known objectives/commitments; searchable visible history; contextual rules explanations; and a map panel when relevant. Show who a private message reaches before it is sent.

**UI-03:** A player can type a natural-language intention, ask for clarification, speak in character, discuss out of character, respond to a prompt, or choose a legal mechanical option. Do not expose implementation terminology such as database revisions or capability tokens in normal play.

**UI-04:** Preserve drafts while other messages arrive. Do not force-scroll away from text being read, steal focus, or impose response countdowns. Indicate unread activity and provide keyboard-friendly navigation, scalable text, selection/copy, and accessible contrast. A sent answer to the GM's clarification, or its withdrawal, holds the answer's field: it takes no keys until the table refuses it or the view moves on, because the attempt allows no second answer for them to start (owner, 2026-12-16, #77).

**UI-05:** Switching between the owner's controlled PCs changes the active character context and private view conspicuously. Prevent accidental submission as the wrong PC. Spectator/administrative views are visibly distinct and never mirrored into agent payloads.

**UI-06:** Owner-only connection indicators may identify clients and failures. Agent-facing statuses use neutral seat terminology. No message such as “waiting for the human” is delivered to an agent.

**UI-07:** Show committed mechanical results promptly. Generating prose must not erase or reroll a result during a delay. Distinguish “outcome recorded; narration pending” from “action unresolved” in owner diagnostics.

**UI-08:** The first release is playable through text and the required map alone. Supplied portraits may decorate identities; generated art, voices and animation are not prerequisites.

### The first window

The owner settled this boundary on 15 December 2026 for the spec that follows G1 ([#34](https://github.com/joeloverbeck/campaign-unfolded/issues/34)). That spec builds the first part of UI-01 to UI-07, the conversation for one seat. The rest of this section stays with G4. The owner has since changed how a sitting starts, stops and loses a seat: where [a sitting at the window](#a-sitting-at-the-window) differs from the table below, it governs. So does [each character's perspective](#each-characters-perspective), for who is told what.

The owner plays one PC in the window while agent seats play the GM and the other PCs. The scene has no prepared decisions and moves by [the beats of free play](time-and-recovery.md#free-play).

| Where | What |
| --- | --- |
| In the window | The conversation, with GM narration, NPC speech, PC speech, attempts, whispers, checks and outcomes told apart. Questions to the GM and their answers, for everyone present or for the GM alone. The GM's clarification of an attempt, with the answer or the withdrawal. The choice to roll or to withdraw when a check is called. Which PC the owner is playing, and who will hear a say before it is sent. Whose say the table is waiting for, in words that do not tell a person's seat from an agent's. A composer that keeps its draft. Earlier lines that stay where the reader left them, with a mark where the unread lines begin. Text that can be made larger or smaller. A light and a dark theme, switched in the window. |
| In the terminal | Launching seats, handing a seat over, taking it back, and the readiness checks. |
| Later specs | Sheets, maps, rules explanations, search, portraits, talk out of character among the players, and watching without a seat. |

The owner selected the window's visual direction on 15 December 2026: [the script table](../../art/rounds/01-conversation/README.md#g-the-script-table-selected). It is one layout in two themes. Who spoke and what kind of thing it was stand in the left margin, and what was said stands to the right. A check opens a dice tray under the last say, and the roll is shown there. The same studies draw a question for the GM alone, the GM's clarification, and the tray waiting for the player to roll or withdraw. The window starts in the dark theme and remembers the choice on this machine.

Until the first rules adapter exists, a stand-in check settles an attempt whose outcome is uncertain. The GM names how hard the attempt is and what the character can tell is at risk, and the player rolls or withdraws ([PACE-17](time-and-recovery.md#free-play)). The table then rolls and records the dice before anyone sees them, and the GM narrates from the recorded result. The stand-in uses no character values, and the rules adapter replaces it. In [spec #40](https://github.com/joeloverbeck/campaign-unfolded/issues/40) everyone present sees every attempt.

Some of what a table does out of character stays out of this spec, each by the owner's decision of 15 December 2026.

- **Talk out of character among the players** waits for a later spec.
- **Taking back a say** is not possible. What is said is said, and a player withdraws an attempt only at a clarification or at a check ([PACE-16 and PACE-17](time-and-recovery.md#free-play)).
- **A kind of exchange for the GM's corrections** is not added. The GM corrects itself in an answer or in its next narration (PACE-16).
- **A roll that settles a question,** such as a roll to know or to notice, belongs to the first rules adapter. Until then the GM answers that the character would have to try.
- **Hidden rolls, and help declared before another character's roll,** belong to the rules adapter too.
- **A safety signal of its own** is not built. The owner can stop the scene, close the window, which pauses and saves, or ask the GM to pass over something.
- **The GM asking a player to invent part of the world** is not a kind of exchange here. The sources dispute it ([S32–S43](sources.md)).

The owner raised no objection to these assumptions when they were put on 15 December 2026, and the spec starts from them. The whole party is in one scene. The state of a beat survives a restart and a handover. The spec decides the stand-in check's dice and numbers, and where the check runs.

Prove this in two steps, as G1 did. First play a new, original scene of free play with stand-in characters and both clients, and prove the pacing there without the window before building the window. Then rehearse privately with the owner's four PCs in a new situation, with the owner at the window. Leave the expedition's authored opening unused and keep rehearsal events out of campaign history. The owner's ceiling for that rehearsal is one live session of about three hours. A rerun after a repair is a new activation.

### A sitting at the window

The owner settled this boundary on 16 December 2026 for the spec that follows [#40](https://github.com/joeloverbeck/campaign-unfolded/issues/40). One spec covers [#82](https://github.com/joeloverbeck/campaign-unfolded/issues/82) and [#83](https://github.com/joeloverbeck/campaign-unfolded/issues/83): the owner plays a sitting at the window from start to stop, with a journal beside the conversation.

| Where | What |
| --- | --- |
| In the window | Seats arriving as the sitting starts. A notice, for the owner alone, when a seat's client drops, and a control that brings that client back to its seat, which leaves the seat with the same controller. Leaving for now. Ending the scene. The journal. |
| In the terminal | The one command that starts a sitting. Now and then, the checks of a new client version and of extra usage. Preparing a rehearsal. Handing a seat over, taking it back, and changing which character the owner plays. |

**Starting.** One command starts the table, the seats' clients and the window. The owner names the table, their character and the clients for the other seats once, when setting the table up. After that the bare command reopens the last table with the same arrangement, and the owner can still name another. Each seat continues its own client session. A seat whose session cannot continue gets a fresh one, brought up to date from what that seat knows. If a check fails, the command says so and stops before it opens anything.

**Leaving and ending are two acts.**

- **Leave for now** saves in the middle of the beat, closes the clients' sessions and stops the table. Closing the window does the same. The same command later goes on from there.
- **End the scene** is a control of its own that asks once more. It tells every seat that the scene is over, gives each a moment to read that, and closes their sessions. The owner can read the scene and use the journal until they close the window.

**What the sitting panel says.** It names a seat only when that seat is missing or still arriving, and says nothing about seats while everyone is at the table. Both follow UI-06: no agent receives the notice.

#### The journal

The journal is a convenience for the owner as a player. It never reaches the table, the GM, a companion, any agent, a transcript or an export.

- **Whose it is.** There is one journal for each character in each campaign. It carries across sittings, and changing character changes the journal. A rehearsal keeps its own, never mixed with the campaign's. It is kept as the window's drafts are, in the table's private data folder.
- **Keeping words.** The owner drags over words within one entry of the conversation, or keeps the whole entry with one click. Both work from the keyboard, and Ctrl+C copies the selected words. A selection does not span entries.
- **An entry** is text the owner can edit freely, under a small label they cannot edit: who said it, in which beat, and whether it was private. Clicking the label goes to that moment in the conversation, as the arrow drawn on an entry does. The owner can also write a note of their own from nothing. Nothing done in the journal changes the conversation.
- **Order.** Entries stand in the order they were added, newest at the bottom. The owner can move one up or down, and can delete one and undo that.
- **Out of scope:** headings, tags, search and export.

#### How it looks, and at what size

The owner selected the visual direction on 16 December 2026: [the notebook and the sitting](../../art/rounds/02-journal/README.md#f-the-notebook-and-the-sitting-selected). The journal stands on the left and shows whole notes, the conversation stays in the centre and never moves, and the sitting panel stands at the upper right. The text size and theme controls move into that panel, so the rail holds only the scene and its seats. A character sheet, when it comes, goes below the panel.

The first window draws its text smaller than the selected studies do. The owner's display is 6144×3456 at scale 2, so 3072 logical pixels wide. There the studies give the conversation 45% of the width, and the window's own constants give it 23% at its first size and 35% at its largest. Those two shares are worked out, not measured in a running window. The rail does not grow with the text. The owner plays at full screen, so this spec corrects it.

- The window opens filling the screen, and starts at the studies' proportions on whatever screen it opens.
- The rail, the journal, the sitting panel and the conversation grow together.
- A− and A+ adjust from there, to larger sizes than today's largest.
- The choice is remembered for every table, wherever its store is.

When the sides are too narrow for the journal and the panel, as in a small window with large text, both fold away: the journal to a ribbon at the left edge, or open while the owner is in it, and the panel to one button that is marked when a seat is missing. Either opens over the conversation without moving it and closes with Escape. Words can be kept while the journal is folded.

#### Proof

One private sitting in a new situation, not the one of #56's rehearsal, which was already wrapping up when the owner left it. The owner starts it with the one command, keeps notes, leaves partway, comes back, and ends the scene from the window. The ceiling is about 90 minutes, and it needs its own activation. Its events stay out of campaign history.

### Each character's perspective

The owner settled this boundary on 23 December 2026 for the spec after [a sitting at the window](#a-sitting-at-the-window). They had played one PC in a divided party while every seat was told everything, and the narration and attempts that kept arriving from places where their character was not broke the immersion. No physical table forces the players to hear each other here. So each player, a person or an agent, gets their own character's perspective: what that character perceives, and nothing else of what happens in the fiction ([KNOW-08 to KNOW-10](characters-and-knowledge.md#each-characters-perspective), [PACE-15 to PACE-20](time-and-recovery.md#free-play)).

| What happens | Who is told, besides the GM |
| --- | --- |
| Narration, and what the world's people say | Those the GM tells it to: everyone in a place, or some of the characters there |
| Words said aloud | The characters in the same place |
| A whisper | The companion it is for. Others in the place see that the two whisper |
| What can be seen of an attempt | The companions in the same place who know the character is there |
| The hidden part of an attempt, and a pass | That player alone |
| What a companion does to a character without their noticing | The player who does it, and that character once they would notice ([PACE-12](time-and-recovery.md#free-play)) |
| A question, a clarification, a check and its roll | That player alone |
| Something heard or seen from another place | Those the GM judges it reaches |

**In the window.** The scene's name and each beat's opening say where the character is. A companion who is not with them shows as “elsewhere”, and nothing more. The composer names who will hear or see a say, as the character believes it. “Privately to…” becomes “Whisper to…”, and the choice between everyone here and the GM alone goes from the question. An attempt has a field for each of its two parts and needs only one of them, and where no companion is there it has a single field. A detail only this character notices is marked as a whisper to them is. A seat whose client has dropped is still named in the sitting panel, wherever its character is, because that is about the table and not the fiction.

**Afterwards.** The window does not offer what happened elsewhere, during a scene or after it. The owner can read it outside the window, in [the transcript of a played scene](transcript.md#the-transcript-of-a-played-scene). What was shown in scenes played before this stays as it was shown.

**What the table can promise.** It decides which seat receives each passage, and nothing else about it may tell a seat that something happened elsewhere ([AC-16](acceptance.md)). It cannot keep the GM from writing, in a passage, something its reader could not know. The first proof measures how often a GM does. How long a wait lasts can still hint that others are busy.

The GM's own hidden rolls, character sheets and maps stay with their gates.

**How it looks.** [Three further states](../../art/rounds/03-perspective/README.md) of the accepted window show the party together, the party apart, and one character alone. The owner decided on 23 December 2026 that they need no new round of alternatives.

**Proof.** Two steps, each with an activation of its own.

1. **Agents only.** A public scene that divides the party, played once with Claude as the GM and once with Codex. The development session that runs it checks every passage against what its reader could perceive, and any slip is dealt with before the second step. The owner reads one short report.
2. **The owner at the window.** One private sitting in a new situation that divides the party early, with a ceiling of about 90 minutes. Afterwards the owner can read the transcript. Its events stay out of campaign history.

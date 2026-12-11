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

**UI-04:** Preserve drafts while other messages arrive. Do not force-scroll away from text being read, steal focus, or impose response countdowns. Indicate unread activity and provide keyboard-friendly navigation, scalable text, selection/copy, and accessible contrast.

**UI-05:** Switching between the owner's controlled PCs changes the active character context and private view conspicuously. Prevent accidental submission as the wrong PC. Spectator/administrative views are visibly distinct and never mirrored into agent payloads.

**UI-06:** Owner-only connection indicators may identify clients and failures. Agent-facing statuses use neutral seat terminology. No message such as “waiting for the human” is delivered to an agent.

**UI-07:** Show committed mechanical results promptly. Generating prose must not erase or reroll a result during a delay. Distinguish “outcome recorded; narration pending” from “action unresolved” in owner diagnostics.

**UI-08:** The first release is playable through text and the required map alone. Supplied portraits may decorate identities; generated art, voices and animation are not prerequisites.

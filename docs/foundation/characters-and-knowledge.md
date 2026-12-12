# Characters, knowledge and recall

## Character authoring and lifecycle

**CHAR-01:** Accept a rich authored dossier alongside a legal mechanical sheet. Support voice/manner, personality, values, fears, relationships, goals, known history, secrets, appearance, and examples of characteristic behavior. Mark fixed facts and deliberately open areas. Avoid reducing a character to three personality adjectives.

The owner, Codex or Claude Code can take any authored PC. Give the incoming controller the character's own voice direction and speech samples from the first decision, including after a handover or fresh start. Keep the full authorized dossier available when a scene calls for more detail. A sample exchange illustrates how the PC might speak under particular circumstances. The other player still decides how their own PC answers, and a hypothetical exchange enters campaign history only if it actually happens in play.

Judge portrayal in a situation the samples leave unanswered. Does the PC notice something that matters to them, speak in their own manner, and make a choice another character could reasonably have made differently? After a consequence or change of controller, look for both the authored voice and the influence of what this PC has experienced.

**CHAR-02:** Supply spoiler-free setting and build constraints before the owner writes the party. Validate the resulting sheets. Assistance translating their concepts into legal abilities is optional; the application must not substitute agent-generated protagonists or silently rewrite their dossiers.

**CHAR-03:** Evolution is permitted without per-change owner approval. Preserve its causal history: an ambition changes after a betrayal, trust changes after a rescue, or a new backstory detail is accepted because it fits the established world. Routine emotional responses need not become a numeric simulation, but meaningful developments should survive context loss.

**CHAR-04:** Role prompts encourage initiative, disagreement where justified, and adherence to the character's perspective. No “help the user win,” “wait for the human's plan,” automatic leader assignment, compulsory sabotage, or omniscient author commentary. Independent judgment includes cooperation when that fits the character.

**CHAR-05:** Death, retirement, disappearance, and departure are persistent lifecycle states. A dead PC cannot continue making ordinary actions. Keep their identity and history; a replacement has a new ID and comes from a owner-authored or explicitly preapproved character. Agents cannot invent an unwanted replacement protagonist merely to keep the run moving. Rules-authorized resurrection, if present, follows its actual requirements.

**CHAR-06:** A permanent party split creates separate scene/story tracks in the same campaign where appropriate, with separate knowledge and clocks. It need not delete a character or declare one side the “real” protagonist. Rejoining merges shared circumstances, not all private memories automatically.

## Knowledge, secrecy, and character continuity

### Separate kinds of information

**KNOW-01:** Store world truth, what someone said, what someone perceived, and what someone believes as different records. An NPC's lie is not a world-state correction. A character's mistaken theory is not a canonical fact. A GM's uncommitted plan is not a future event that must happen.

Each relevant fact/claim needs an identity, subject/entity references, validity time or interval, source event/document, and permitted audiences. An observation records who learned it, when, how, and whether it is direct observation, testimony, or inference. Inferences retain uncertainty and their supporting information.

**KNOW-02:** A seat may know the public rules and table discussion while its PC lacks some fictional information. Maintain this distinction explicitly where the system permits it. Private side scenes are hidden from other seats by default, rather than relying solely on an instruction to ignore a visible transcript. Real tabletop practice varies; both private channels and explicit player/character knowledge separation have precedents. [S10](https://ir.cwi.nl/pub/29052/Uncovering-Seams-in-Distributed-Play-of-Tabletop-Role-Playing-Games.pdf) [S11](https://fate-srd.com/fate-core/using-aspects-roleplaying)

**KNOW-03:** Enforce audiences in every route: live chat, context assembly, search, summaries, handouts, maps, error messages, exports, notifications, and restart recaps. Filter before content reaches a model, including before summaries are generated. Never generate a global secret-bearing summary and ask each player to ignore irrelevant parts.

**KNOW-04:** Private in-character communication must be possible in the fiction. A whisper channel does not let separated PCs communicate through a wall or across a continent without an appropriate means. Table-level private discussion is labeled as such and does not automatically transmit knowledge to characters.

**KNOW-05:** Disclosure is an event. Telling another PC a secret updates that recipient's knowledge with the actual communicated claim; it does not automatically reveal the underlying truth to the whole party.

When one PC tells another something privately, the GM's seat hears it too. The GM is the table's referee and needs the confidence to keep later narration consistent. The other PCs do not hear it, and NPCs act on it only if the fiction lets them. This is the [owner's decision of 2026-12-12](https://github.com/joeloverbeck/campaign-unfolded/issues/14#issuecomment-7644604057); the first build of #14 kept confidences from the GM.

**KNOW-06:** PC and NPC dossier records distinguish original characterization, fixed facts, evolving relationships, current motives, and new accepted backstory. Keep a dated history of changes. Permit sincere development, conflict and flawed decisions; do not score roleplay only by mechanical optimization.

### Memory that survives a model session

Keep three complementary layers:

1. **Canonical records:** immutable accepted events, current mechanical state, world facts and their revisions, audience history, commitments and unresolved decisions.
2. **Retrieval indexes:** entity/alias references, locations, topics, fictional time, relationships, objectives, and source links. Begin with local full-text and structured queries; do not require a paid embedding service.
3. **Derived memory:** per-seat recaps, summaries and character journals, all with provenance and version. These are replaceable aids, not substitutes for the underlying records.

**MEM-01:** A context packet contains the seat's role and character, current scene, relevant state, outstanding requests, recent visible events, active motives/relationships, and retrieved earlier material. It need not contain the whole campaign.

**MEM-02:** Prompt/context compaction and CLI auto-memory are not authoritative campaign storage. A replacement GM or PC session must reconstruct the role from server data. Session folders and notes are separate for each campaign, role, and controller epoch.

**MEM-03:** Support recall of an incident's concrete details, changed facts, temporal order, and information learned in separate sessions. When evidence is absent, a seat should express uncertainty or ask rather than fabricate memory.

**MEM-04:** Retrieval should surface relevant past events from current cues, not only direct “remember X” requests. Test whether prior experiences change decisions and relationships even when the character does not recite a summary.

**MEM-05:** After a correction, invalidate derived summaries and retrieval entries whose provenance is superseded. Preserve historical beliefs where appropriate; a later reveal changes current knowledge without pretending a character always knew it.

FIREBALL supports the value of connecting dialogue with actual structured game state, while LongMemEval supplies useful categories for testing retrieval, temporal reasoning, changed knowledge, and abstention. These studies motivate the design and evaluation; they do not prove this product will run a flawless long campaign. [S12](https://arxiv.org/abs/2305.01528) [S13](https://arxiv.org/abs/2410.10813)

### Limits of the secrecy promise

**KNOW-07:** Agents must not be told which seats are human, how many humans participate, who owns the app, or which provider controls other seats. Agent-facing names, status messages, paths, prompts, and controller handover messages must remain neutral. Administrative controller metadata is owner-only.

This requirement prevents disclosure. It cannot guarantee that a model never infers a controller type from writing style, behavior, or timing. Likewise, denying adventure files and web access does not erase possible prior model knowledge of a published adventure. Player instructions must require decisions based on available character knowledge; behavioral evaluations must probe improper use of hidden information. Do not market the system as proving that a pretrained model has never encountered an adventure.

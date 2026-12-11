# Product and scope

Campaign Unfolded is a recreation project. The owner wants to come back to this particular party to find out what the companions do next and what the GM has in store. A good session puts an interesting situation before the owner, gives them a compelling decision to make, and gives their companions room to act from their own perspectives. Their choices and losses stand when the table meets again.

The founding allocation covers publishing these foundations. The owner continues Cuba Libre Unfolded in parallel, works occasionally on Baseball Highlights Unfolded, and works on unfolded-tabletop as their shared dependency. Founding uses a bounded share of that recreation time. Expansion begins with the owner's selection of a first implementation spec. The owner judges whether mixed play is worth continuing. See the [release criteria](acceptance.md) and the [founding constitution](../principles/principles-for-repos.md) (`PURP-1`, `PURP-2`, `WORK-1`).

The known starting point is existing Unfolded agent-seat play. Whether it can sustain an RPG with separate knowledge, meaningful table decisions and campaign recovery is open. At G1, a small original scenario exercises waiting, isolation and reconnection with real clients before investment in a large interface. Mixed play of the published adventure supplies the evidence for the desired experience.

## Product outcome

The owner can create a party of approximately three or four characters, launch a GM and the required agent players through existing subscriptions, and play a published adventure without reading its secrets. The owner can control any subset of the party, including none. Every character has meaningful strengths, weaknesses, resources, relationships, and independent motives. Other seats behave as fellow players with their own judgment; they do not appoint the human as leader or wait for the human to invent every plan.

The application preserves the campaign across arbitrary breaks, enforces the selected RPG's mechanics, restricts information by role and character, and records an identifiable account of play that another repository can turn into a voiced video. The first release completes one bounded adventure and carries its consequences into a subsequent adventure.

**Success means a complete, enjoyable RPG experience with fair consequences and recoverable state.** A convincing opening conversation, a dice roller, or several agents exchanging prose is insufficient.

## Settled table decisions

These product decisions govern future specs. The project owner decides changes to them.

| Area | Decision |
| --- | --- |
| Platform and language | Rust and Bevy desktop application. Ubuntu Linux is the initial target. Other platforms are deferred. |
| Presentation | Conversation-centered interface, with maps/position information where the rules or situation require it. A simulated 3D tabletop is unnecessary. |
| GM | One independent Claude Code or Codex session runs the adventure, portrays NPCs, adjudicates, and manages continuity through local tools. |
| Party | Approximately 3–4 PCs; avoid hard-coding exactly four into persistent data or protocols. |
| Controllers | The owner may control any subset of PCs, including all or none. Agent seats may use either supported client. |
| Billing | Existing Claude Code/Codex subscriptions only. No separately billed model APIs, embeddings, summarization, voice, or automatic fallback. |
| Launching | Manual session launching is acceptable with clear, generated instructions. Automatic launching is not required for release one. |
| Genres | Fantasy, recognizable-world investigative horror, and science fiction are all welcome. Campaign quality matters more than selecting a favorite genre. |
| Preferred play | Dangerous exploration and resource pressure; NPC negotiation and factions; relationships, ambitions, and disagreements within the party. |
| First experience | One short, complete adventure, with a route to continue the same characters and world. Short is a scope goal, not a wall-clock deadline. |
| Material | Adapt a strong published adventure. The owner may purchase the necessary PDFs privately. |
| Rules | Faithfully implement the selected published rules. Let the computer handle technical detail. Do not silently simplify mechanics for agent convenience. |
| Spatial precision | Whatever the actual rules and adventure warrant; no imposed universal grid or universal theater of the mind. |
| Adventure deviations | Campaign-specific: an open sandbox and a premise-focused adventure can have different agreed boundaries. |
| Initial characters | The owner creates them within the selected setting and character-building limits. Do not replace them with agent-created protagonists. |
| Subsequent characterization | Agents may develop relationships, ambitions, emotional responses, advancement, and previously unspecified backstory while respecting established characterization and facts. |
| Party conflict | Secrets, refusals, damaging disagreements, betrayal, physical conflict, and permanent party splits are permitted possibilities. They are not mandatory plot devices. |
| Mortality | Apply normal injury and death rules, including permanent death. No hidden rescue, fudged result, or retrospective protection. |
| Rewinds | Correct genuine software, rules, or GM mistakes only. Valid decisions and random outcomes stand. No routine alternate-choice branches or reroll fishing. |
| Pace | Every seat has unlimited real-world thinking time. Slow responses and disconnections do not create fictional penalties. |
| Table communication | Support what real players do: character speech, action descriptions, table discussion, rules questions, challenges to rulings, and private communication. |
| Secrecy | Protect GM material. Default private scenes to involved seats plus GM, while honoring information the rules explicitly make public. Maintain player/character knowledge distinctions. |
| Human identity | GM and player agents receive no controller-type information and no instruction to favor a human. |
| Persistence | Stop and resume within a scene or pending action; do not require completing an adventure first. |
| Transcript | Record GM/player speech, actions, outcomes, and identities with stable references for downstream audio/video. |
| Live authoring | Prefer prepared programming. The live GM changes validated data, not application code. |
| Distribution | Public application; personal campaigns and restricted game material stored separately and privately outside the checkout. |

**Starting defaults.** Begin with four PCs, English play and interface text, and optional supplied portraits. An ordinary exit pauses the campaign globally. Continuing all-agent play requires an explicit selection. Spectators receive an audience-filtered view. These defaults may change without reopening the product goals. Original repository material uses the MIT license. Check dependency compatibility when adding code.

## Scope of the first release

### Required

- One complete published adventure using one supported ruleset and owner-authored legal PCs.
- One GM and up to four initial PC seats, including mixed-client, all-agent, and all-human-PC configurations.
- Independent character contexts, private scenes, split-party continuity, and contested PC actions.
- Natural-language intentions plus validated rules execution, dice, resources, initiative, injury, death, advancement, and relevant spatial constraints.
- Chat UI, sheets, accessible rules explanations, private messages, pending decisions, and the map representation required by the first game.
- Automatic durable recording, restart recovery, controller handover, mistake correction, and continuation into another adventure under the same rules.
- Subscription-only client profiles and manual launch/resume instructions.
- Exportable transcript with stable events, utterance segments, speakers, actions, visibility, and correction provenance.
- Public original application code and tests, with private content stored outside its repository.

### Deferred

- A second complete RPG system; a generic visual rules editor; arbitrary executable rule scripting.
- Automatic purchase of books, arbitrary-PDF conversion with no validation, or automatic perfect campaign preparation.
- Public multiplayer hosting, accounts, remote matchmaking, or a GM marketplace.
- 3D miniatures, animated characters, generated artwork, TTS, speech recognition, audio editing, and video rendering.
- Automated GUI launching of every client, fully unattended recovery from provider login challenges, and guaranteed completion despite subscription exhaustion.
- A guarantee of flawless prose, perfect long-term roleplay, or a year-long autonomous campaign without maintenance.

The architecture should permit later additions without building speculative infrastructure for every possible RPG now.

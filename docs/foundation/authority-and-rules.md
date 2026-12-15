# GM authority and rules resolution

## Responsibility and authority

The server is authoritative for state and outcomes; the GM is authoritative for appropriate fictional interpretation within the chosen rules and established facts; each player controls their PC's voluntary choices.

| Responsibility | GM/session duty | Required server support |
| --- | --- | --- |
| Preparation | Understand the adventure, identify motives and likely developments, prepare contingencies. | Versioned source references, package validation, dependency/coverage report. |
| Scene framing | Establish where and when play occurs, who is present, and what is perceptible. | Scene roster, locations, fictional clock, audience projection. |
| NPC portrayal | Give NPCs distinct motives, knowledge, and behavior. | Persistent NPC identities, facts known by each NPC, resources and relationship records. |
| Adjudication | Interpret intent, stakes, applicable rules, and permitted situational judgment. | Check requests, rule references, typed modifiers, legality checks. |
| Randomness | Request authorized rolls and interpret their established consequences. | Server-owned dice; durable outcomes; no selective rerolling. |
| Combat and hazards | Choose NPC behavior and apply the rules' sequence. | Initiative, action economy, reactions, ranges, injuries, conditions and death. |
| Exploration | Resolve movement, discovery, searching and resource use. | Maps/zones, travel actions, equipment, durations, visibility. |
| Social play | Portray interests, negotiate, resolve opposed actions fairly. | NPC motives, commitments, social rules and consequences; no automatic human deference. |
| Secrets and clues | Reveal information through legitimate events; preserve what is still unknown. | Separate truth, claims, observations and beliefs; controlled reveals and handouts. |
| World developments | Advance factions, threats and consequences when fictional time/actions warrant. | Persistent clocks/agendas with explicit advancement events. |
| Spotlight | Give every relevant seat an opportunity to participate. | Fair speaking/decision queues and explicit response barriers. |
| Continuity | Recall prior events and respect changed facts. | Retrieval with provenance, entity histories, resumable preparation notes. |
| Unexpected actions | Improvise consistent content and make allowed rulings. | Validated data additions; declared limits; no runtime source-code edits. |
| Closure | Recognize resolution, apply advancement and prepare aftermath. | Session/adventure lifecycle events and campaign carryover. |
| Errors | Acknowledge and repair a real mistake without turning it into an opportunity to reroll. | Correction records, affected-event analysis, consistent recovery. |

### Authority limits

- **AUTH-01:** Players declare attempts. They cannot directly grant themselves success, create inventory, move through obstacles, revise world truth, or control another PC.
- **AUTH-02:** The GM cannot silently alter a die result, waive a supported mechanic, erase a valid loss, retroactively change an established secret to defeat a player theory, or choose another PC's voluntary response.
- **AUTH-03:** Published rules may themselves permit compulsion, fear, magic, or opposed social effects. Implement those accurately and record their basis. “PC agency” is not permission to ignore an actual rule.
- **AUTH-04:** Distinguish rules-permitted judgment from a house rule. Campaign house rules must be explicit, versioned, and agreed before being applied. Release one defaults to published rules with the agreed optional-rule selection.
- **AUTH-05:** A player's invented past must respect established canon. Backstory that claims mechanical benefits, privileged information, authority over an NPC, or a decisive new world fact needs GM adjudication before becoming true. Modest consistent characterization should not trigger owner approval prompts.
- **AUTH-06:** GM omniscience is not NPC omniscience. NPC actions must use the NPC's own knowledge and plausible inferences, not all information available to the GM.

## Rules fidelity and action resolution

### Rules coverage

**RULE-01:** Maintain a private, versioned coverage matrix linking each implemented procedure to its authoritative source location, relevant options, implementation, and meaningful checks. Classify entries as supported, outside the installed content selection, or unsupported/blocking. Uncertainty must be visible to preparation/repair workflows.

**RULE-02:** Include character creation and advancement for every offered option; skill checks and opposed checks; resource expenditure; appropriate dice/push/reroll procedures; combat and defense; conditions and recovery; injury and death; equipment and inventory; magic if offered; exploration/travel; and all special procedures required by the complete selected adventure. These are implementation categories, not a substitute for reading the actual rules.

**RULE-03:** Do not replace an unsupported rule with “the GM rolls something plausible.” Use a clearly supported general adjudication procedure where the RPG provides one. Otherwise pause the affected resolution with a precise missing-capability report. Repair occurs outside live play; the campaign can resume afterward.

**RULE-04:** The GM may choose modifiers and difficulties only within the rule's allowed judgment. Explain the player-visible basis of a ruling without revealing hidden information. Keep secret inputs in a privileged audit record.

**RULE-05:** UI text, agent actions, simulation tests and replay all use the same domain rules. Bevy must not maintain an alternative mechanical state.

**RULE-06:** Production randomness is generated locally by a tested random source with unbiased mapping to the required dice/distributions. Use appropriate fresh entropy, conceal seeds/internal state, and prevent draw-peeking or selective acceptance. Deterministic test seeds are permitted in test mode. Canonical replay consumes recorded outcomes, without asking a model to reproduce a roll.

### Resolution lifecycle

1. A seat submits an intention against its current view and a unique request ID.
2. The GM may clarify the attempt, method, stakes, and targets. Ambiguity is not silently resolved against the player.
3. The server validates prerequisites and opens any required response/check window.
4. The GM selects a rule-backed resolution; the server computes known inputs and constrains discretionary inputs.
5. The authorized seat accepts, chooses a legal option, reacts, or passes where the rules permit. A response opportunity does not require unanimous agreement with the outcome.
6. The server draws and **durably records** random outcomes before revealing them. An interrupted or repeated request returns the same result.
7. Legal follow-up choices, such as a rules-permitted push, run as explicit steps. The GM cannot discard an inconvenient result.
8. The server commits the resulting state changes and audience-specific outcome records atomically. Narration describes that committed result.
9. The next decision is opened only after the outcome is recorded and relevant audiences can retrieve it.

In free play, steps 2 and 5 happen as [PACE-16 and PACE-17](time-and-recovery.md#free-play) describe.

A recorded roll can be awaiting completion of its mechanical consequences after a crash. That is a recoverable workflow state, not permission to draw again. A transport retry is not a new game action. Model-generated prose itself is not guaranteed reproducible; accepted prose is retained rather than regenerated during replay.

### Open-ended play

Natural-language actions remain first-class. Buttons are shortcuts and explanations, not a complete menu of what a character can attempt. The GM can resolve unanticipated plans using the RPG's actual general procedures. New NPCs, locations, connections, motives and facts can be added as data after checking established constraints.

No arbitrary code evaluation, shell execution, SQL, or file-path write operation belongs in the live GM's game-tool interface. If genuinely new executable behavior is required, pause and use the developer workflow. Do not normalize mid-session programming as part of being a GM.

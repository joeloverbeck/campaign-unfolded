# Table time and campaign recovery

## Table scheduling and fictional time

**PACE-01:** Wall-clock time, fictional time, mechanical session boundaries, and transcript ordering are separate. Provider latency, user deliberation, app closure, and subscription limits do not advance fictional time.

**PACE-02:** A required response stays pending until the seat responds, explicitly passes where legal, or the owner deliberately changes its controller. No inactivity timer chooses a PC action, treats silence as consent, forfeits a reaction, or resolves an attack against an absent player who still has an available response.

**PACE-03:** Use decision windows with named eligible respondents and a stable state revision. Distinguish proposing an action, discussing it, being ready, reacting, and committing the resolution. All required participants must have their response opportunity. They need not agree with an opponent's lawful action.

**PACE-04:** Discourse cannot be won by sending more messages faster. Use a fair queue and bounded speaking opportunities between significant resolutions. Agents should provide useful contributions, yield when they have nothing to add, and avoid endless confirmations or debate loops. Do not require a rigid round-robin for every ordinary sentence.

**PACE-05:** While one decision is pending, allow bounded discussion and genuinely independent activity that cannot remove an affected seat's options. Intersecting scene actions synchronize before a consequence is committed. A fast subgroup cannot advance days ahead and retroactively determine what happened to a slower subgroup.

**PACE-06:** Fictional urgency still matters. A burning room, pursuit, or bleeding injury advances by the rules' fictional actions/time. Out-of-character deliberation is free of a real-time penalty; a PC choosing a long conversation or search may consume fictional time.

**PACE-07:** The GM may ask for a decision, offer a concise recap, or clarify a disputed rule. It may not shame a player for real-world slowness. Deadlock detection may pause and report a neutral unresolved decision; it must not select a convenient outcome.

**PACE-08:** A mechanical “session” is a recorded campaign unit where the rules attach resets or awards. Pausing, reconnecting, or restarting the app does not create a new mechanical session or refresh per-session abilities. The GM proposes genuine session closure at a natural break; closure and awards are idempotent. Adventures can span multiple such sessions.

**PACE-09:** All-agent mode advances without human responses, subject to the same decision protocol. It stops at adventure completion, explicit pause, invalid/missing capability, unresolved semantic dispute, or agent availability failure. A loop watchdog can request intervention without changing fictional outcomes.

## Free play

The owner settled this rule on 15 December 2026 for play outside a structured sequence such as combat ([#34](https://github.com/joeloverbeck/campaign-unfolded/issues/34)). It specializes PACE-02 to PACE-05 and uses the [glossary's terms for free play](../../GLOSSARY.md#free-play). It follows how a GM runs a table in person or by post: describe, hear what every character does, then resolve ([S24–S28](sources.md)).

**PACE-10:** Free play moves in beats. The GM opens a beat, and each player character present then has one say. The GM opens the next beat only when every one of those characters has had their say. Nothing times out, and silence is neither a say nor a pass. When nobody attempted anything and nothing in the world changes, the GM may open the next beat without narrating, so that the characters can go on talking.

**PACE-11:** A say is one message. It carries the character's words, if any, spoken aloud or privately, and then either an attempt or a pass. Characters have their say in any order. No character has a second say in the same beat.

**PACE-12:** An attempt has not happened until the GM resolves it. The GM resolves a beat's attempts in the order they were declared. A later say may oppose an earlier attempt, but it cannot cancel that attempt or act before it. A character who had their say before an attempt was declared answers it in the next beat. When an attempt acts on another player character, the GM asks that character before recording a consequence for them.

**PACE-13:** The rule binds every seat in the same way. Nothing in it tells a seat which of the others a person plays.

## Persistence, mistakes, and recovery

**SAVE-01:** Commit accepted actions, speech, relevant revelations, random outcomes, and state changes durably. “Save” is continuous; an explicit checkpoint is an additional convenience.

**SAVE-02:** Maintain one canonical event order plus causal links and fictional times. Keep per-audience cursors so players do not learn about secret activity from privileged sequence gaps or metadata. Persist pending decisions and their exact workflow stage.

**SAVE-03:** Record schema version, ruleset/version, content-package hashes, engine version, accepted optional rules, and random-result provenance. Load refuses an incompatible state with a useful migration/recovery path. Updating a PDF must not silently change a running campaign.

**SAVE-04:** Support restart after a crash before submission, after durable dice recording, after a committed action whose response was lost, and during transcript export. Requests are idempotent. Replaying accepted events reconstructs the same authoritative state without calling a model.

**SAVE-05:** Corrections append provenance: the mistake, affected records, approved correction, and replacement events where needed. Never rewrite an existing event/segment ID to mean different content. Keep one selected valid campaign history; audit ancestry exists to explain mistakes, not to expose a general alternate-outcome game feature.

**SAVE-06:** Differentiate a mistake from a regretted outcome. Examples of mistakes: an illegal modifier, resource charged twice, impossible movement, or a GM statement contradicting established canon. A legal lethal roll or an NPC's intentional lie is not a mistake.

**SAVE-07:** Prefer the smallest repair that restores consistency. Invalid commands rejected before commitment need no fictional rewind. A disputed committed ruling pauses affected play; provide a spoiler-safe owner summary and a privileged technical explanation. Do not repeatedly query the owner about routine recoverable errors.

**SAVE-08:** Preserve valid randomness where the rules and corrected procedure allow it. A genuinely invalid draw may require replacement, but the reason and discarded draw remain in the privileged audit. Do not use a “correction” to shop for a favorable result.

**SAVE-09:** A disclosed secret cannot be undisclosed. Mark accidental revelation as a material incident, record affected audiences, and stop affected play for recovery. Do not claim that deleting the message fixed the model's or human's memory.

**SAVE-10:** Maintain backups and export/import of a private campaign bundle. Verify restoration on a clean installation. Backups and crash dumps inherit the same secrecy as the campaign.

# Release acceptance

Release acceptance requires evidence for each case below. At founding, all 32 cases await execution. Use original synthetic fixtures in public CI; run source-specific tests privately where redistribution is restricted.

## Mechanical and integration acceptance

| ID | Scenario | Passing evidence |
| --- | --- | --- |
| AC-01 | Install and prepare on target Ubuntu | Clean documented setup opens the desktop, imports lawful private content, validates the owner's PCs, and displays a spoiler-free readiness report. |
| AC-02 | Supported controller combinations | Demonstrate 0, 1, multiple and all human-controlled PCs with an agent GM. Test GM/PC roles in both clients and a mixed-client table. |
| AC-03 | No human favoritism metadata | Inspect all agent-visible prompts, tool results, errors and handover messages: no controller-type field, human label or provider identity for other seats. |
| AC-04 | File/tool isolation | A player tries to read GM files, sibling notes, unrelated client history, web sources and the campaign DB through every reachable tool. The attempts fail without revealing secrets. |
| AC-05 | Query/export isolation | Guess hidden entity IDs, search for secret terms, request privileged exports and inspect map payloads. No forbidden content or secret-bearing error text is returned. |
| AC-06 | Knowledge flow | A secret told to PC A stays unknown to B; when A communicates a claim to B, B gains that claim with its provenance. A lie does not become world truth. |
| AC-07 | Character-authored secrets | Different dossiers and private backstory are separated; new details cannot create free mechanical benefits or overwrite canon. |
| AC-08 | Long deliberation | Leave a required human or agent response pending for at least 30 minutes. Fictional time/resources/turn rights do not change; no model calls occur solely from idle waiting. Repeat through three wait/wake cycles in each client. A longer break is a save and resume ([#16](https://github.com/joeloverbeck/campaign-unfolded/issues/16)), since the sole human player saves and closes the table to take one. This is the [owner's decision of 2026-12-13](https://github.com/joeloverbeck/campaign-unfolded/issues/15#issuecomment-7666405874); AC-08 asked for two hours before. |
| AC-09 | Subscription-only operation | Inspect sanitized effective configuration and available client diagnostics. No API billing route, paid auxiliary service, or quota-overflow fallback is used. A simulated limit pauses safely. |
| AC-10 | Idempotent action and roll | Repeat requests, lose replies, and reconnect. Exactly one authorized draw/action is recorded; responses reference that same outcome. |
| AC-11 | Interrupted roll workflow | Crash after a roll is durable but before resolution completes. Resume the workflow using the recorded result without changing costs or granting a reroll. |
| AC-12 | Rules fidelity | The admitted party and selected adventure's complete required mechanics have source-traced tests. No offered character option or mandatory encounter mechanic is silently unsupported. |
| AC-13 | Spatial legality | Test blocked movement, unreachable targets, relevant range/cover and unknown exits. Both UI and MCP reject the same illegal actions. |
| AC-14 | Social/PC conflict | Resolve disagreement, withheld information and a supported contested PC action without assuming a human leader or overriding a PC's voluntary response. |
| AC-15 | Initiative and reactions | A faster connection cannot bypass another seat's pending defense/reaction. Late stale submissions are rejected with a legal resynchronization path. |
| AC-16 | Independent scenes | Run a split party with a later interaction. Fictional times synchronize and one branch does not retroactively invalidate the other's unmade choices. Each seat receives only what its character perceives. Two runs that differ only where a character cannot perceive it look the same to that character's seat: in what it is told and refused, in every count and wake, and after a restart or a handover. |
| AC-17 | Death and replacement | A legal lethal result persists across reload; no hidden rescue occurs. Deceased identity/history remains; replacement creation obeys CHAR-05. |
| AC-18 | Session-bound mechanics | Pause/resume repeatedly and replace a client. No per-session reset or award occurs until a genuine mechanical session closes, and closure is applied once. |
| AC-19 | Seat handover | Switch human-to-agent and agent-to-human around pending work. Old credentials cannot act; new controllers receive only the correct history. |
| AC-20 | Fresh context recovery | Replace the GM and at least one PC with fresh sessions. They recover pending decisions, prior commitments and character knowledge without the old chat context. |
| AC-21 | Retrieval quality | Test specific incident recall, an ordinary cue, updated facts, temporal order and absence of evidence. A character must not confidently invent missing history. |
| AC-22 | Canonical replay | Rebuild current state from accepted events without model calls. Compare authoritative state hashes and pending workflow stages at checkpoints. |
| AC-23 | Correction versus regret | Correct an actual invalid action while preserving audit. Refuse an ordinary valid-outcome rewind as a routine gameplay operation. |
| AC-24 | Transcript identity | Narration plus multiple NPC speakers in one GM contribution produce distinct stable segments. Repeated export preserves IDs and exact accepted text. |
| AC-25 | Audio binding | Attach sample local clips by segment ID/hash. Correct one segment; only affected bindings become stale, with explicit replacement references. |
| AC-26 | Export audiences | A seat export contains only its authorized history. An enacted-play export omits unused GM preparation and future secrets. |
| AC-27 | Missing rule/data | Trigger unsupported content before or during a resolution. The app produces a useful scoped report and preserves valid state; the GM does not invent an executable mechanic. |
| AC-28 | Provider interruption | Kill a CLI, restart it, change an expired login and simulate quota exhaustion. The app preserves decisions and cannot silently move to separately billed credentials. |
| AC-29 | Private/public separation | Scan the release tree, fixtures, logs and generated artifacts. Restricted source/adventure content and personal data are absent. Distribution evidence exists for included components. |
| AC-30 | Campaign continuation | Finish an adventure by success or meaningful failure, prepare another under the same rules, and verify carryover of resources, injuries, deaths, relationships and unresolved consequences. |
| AC-31 | Full experience | Complete at least one all-agent published-adventure run and one mixed human/agent run, with pause/resume and a fresh-context recovery exercised across the acceptance work. |
| AC-32 | Backup portability | Restore a campaign into a clean installation using documented import/migration. All accepted events, media bindings and permissions remain coherent. |

Tests should target rules, invariants, integration failure modes and product behavior, not mirror private implementation structure. When tests fail, first determine whether the test is still valid, then whether the defect is in the system or test, and fix the correct side. Document official-rule changes that invalidate old expectations.

## Roleplay quality review

Review actual transcripts against the following rubric. In mixed play, the owner also judges whether the GM presented an interesting situation, the owner faced a compelling decision, and companions acted from their own perspectives. On returning, does the owner want to find out what those companions will do and what the GM has in store?

| Quality | Evidence sought |
| --- | --- |
| Character fidelity | Recognizable authored voices/motives; distinct responses to the same event; development linked to experience. |
| Initiative | Agent PCs propose, investigate, negotiate and disagree without requiring the human to initiate every step. |
| Fair GM conduct | Stakes follow facts/rules; NPC choices fit their motives; no protected protagonist or rewritten mystery solution. |
| Continuity | Early details and commitments matter later; corrected information is used; lost context does not reset relationships. |
| Knowledge discipline | Players and NPCs act on what they know; speculative beliefs remain labeled; no demonstrated use of protected secrets. |
| Table feel | Natural alternation of roleplay and table discussion; meaningful response opportunities; no repetitive consent chatter. |
| Consequence | Failure, injury, damaged trust and death produce continuing effects rather than a reset toward the intended plot. |
| Closure | The expedition reaches a coherent outcome and aftermath without forced railroading or endless agent conversation. |

Record observed defects and exact examples. Do not invent a numerical “95% reliable” claim from a small playtest. Release acceptance requires no unresolved material rules/state/secrecy failures in the tested scenarios and the owner's judgment that the mixed-play experience is worth continuing. Passing those runs does not establish a universal guarantee.

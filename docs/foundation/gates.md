# Release gates, risks and implementation order

The owner accepted [the G0 source review](https://github.com/joeloverbeck/campaign-unfolded/issues/4) for private development. The proposed Forbidden Lands desktop adapter's public distribution basis remains unresolved. The owner accepted the [G1 seat trial and private portrayal rehearsal](seats.md#the-first-seat-trial) on 14 December 2026 ([rehearsal result](https://github.com/joeloverbeck/campaign-unfolded/issues/17#issuecomment-7688371386)).

On 15 December 2026 the owner selected **free play at a table you can read** for the next spec ([#34](https://github.com/joeloverbeck/campaign-unfolded/issues/34)). The owner plays one PC in a first desktop window, in a scene with no prepared decisions, while agent seats play the GM and the other PCs. One spec covers both concerns of #34: [pacing free play by beats](time-and-recovery.md#free-play), including how a player and the GM speak out of character, and [a first window that shows the conversation](playing.md#the-first-window). It takes from G2 and G4 only what that play needs, so the scene drives the kernel (`WORK-6`). The first rules adapter, sheets, maps, Weatherstone and launching seats from the window stay with their gates. Implementation begins with a separate activation.

On 16 December 2026, after that window's [private rehearsal](https://github.com/joeloverbeck/campaign-unfolded/issues/56), the owner selected **a sitting at the window from start to stop, with a journal** for the next spec ([#82](https://github.com/joeloverbeck/campaign-unfolded/issues/82) and [#83](https://github.com/joeloverbeck/campaign-unfolded/issues/83) together). [A sitting at the window](playing.md#a-sitting-at-the-window) sets its boundary. It starts the table, the seats' clients and the window with one terminal command, because the rehearsal showed the cost of starting each by hand. The owner chose G3, the first Forbidden Lands rules adapter, as the spec after it.

On 23 December 2026, after playing that spec's [private sitting](https://github.com/joeloverbeck/campaign-unfolded/issues/118), the owner selected **each character's perspective** for the next spec, ahead of G3. [Its boundary](playing.md#each-characters-perspective) gives each player, a person or an agent, only what their own character perceives, and lets the owner read the whole of a played scene outside the window. It takes from G4 the private scenes that play needs, and from G6 only a readable transcript. G3 comes after it. Implementation begins with a separate activation.

## Implementation milestones and release gates

| Milestone | Deliverable | Exit condition |
| --- | --- | --- |
| G0 — Sources and distribution | Exact rules/adventure corpus, private source manifest, preliminary coverage/rights matrix, spoiler-free starting brief. | The chosen first game can be implemented from actual sources; uncertainties are explicit; no unlicensed content is promised as public. |
| G1 — Subscription seats | Minimal original scenario, real clients, seat-bound tools, verified isolation and waiting. | Each backend can play and resume under subscription billing, with correct permissions and no idle model polling. Validate this before building a large UI. |
| G2 — Authoritative kernel | Commands/events, transactional store, decisions, dice workflow, role projections and correction model. | Deterministic invariant, duplicate-request, crash and privacy tests pass. |
| G3 — First rules adapter | Legal character creation, relevant core mechanics, advancement and source-traced coverage. | All admitted character/adventure mechanics work; unsupported content is refused explicitly. |
| G4 — Desktop play loop | Conversation UI, sheets, maps, private channels, owner controls and safe controller handover. | An original representative scenario works through UI and agents with equivalent rules. |
| G5 — Prepared published adventure | Validated private Weatherstone package, complete GM duties, source-linked retrieval and private notes. | An all-agent run reaches a valid outcome; fresh-context continuity and secrecy checks pass. |
| G6 — Export and recovery | Stable utterance IDs, typed transcript, audio manifest, correction handling, backup/restore. | Downstream binding/export demonstrations and relevant AC checks pass. |
| G7 — Playable release | Full acceptance evidence, installation/runbook, private-content setup and public distribution review. | Mixed play is enjoyable and coherent, the adventure completes, and consequences survive into a continuation. |

Milestones can share implementation work, but G1 is an early feasibility gate. Do not spend most of the project on presentation before proving the subscription clients can wait, reconnect and remain isolated.

A blocker in one provider is not permission to silently drop support for it. Report evidence and either fix the integration or obtain an explicit scope revision. Likewise, a rights blocker can keep a system-specific component private without preventing work on the original generic application.

## Risks, limits, and practical responses

| Risk | Required response |
| --- | --- |
| Fluent but inconsistent narration | Ground narration in committed state, require source-linked GM updates, detect contradictions where possible, and provide auditable corrections. Natural-language consistency remains an evaluated limitation. |
| Agent knows published secrets from prior training | No source/web access in player profiles; character-knowledge discipline and behavioral tests. Do not claim memory erasure. |
| Controller inferred from style/latency | Remove explicit identity disclosure and avoid time-based advantages. Do not promise perceptual indistinguishability. |
| CLI settings or inherited tools bypass isolation | Validate effective tools/read access with adversarial probes; use an outer verified boundary where needed; refuse unsafe admission. |
| Subscription limits and client updates | Pause safely, keep local canonical state, pin/test profiles, and require explicit subscription-only authentication. |
| Long waits fail in a particular client | Use a validated native helper/event mechanism or explicit resume; never replace the problem with recurring model polling. |
| Arbitrary new rules appear in a later supplement | Require package admission/coverage checks and an engine update before that content is offered. |
| Book/PDF conversion errors | Trace rules/data to source pages and validate privately; do not make the owner read spoilers to supervise routine extraction. |
| Copyright/license assumptions | Separate private source-derived material; record component-specific permissions; do not infer software rights from free PDFs or an unrelated SRD. |
| All-agent discussions loop or become overly agreeable | Use distinct character motives, fair bounded discourse, specific pending decisions, evaluation, and a neutral pause on unresolved deadlock. |
| Character replacement/session reset loses personality | Reconstruct from authored dossiers plus event-sourced changes and relationships, not just a generic “play a rogue” prompt. |
| A faithful lethal game ends early | Record the valid outcome. Continue with owner-authored replacements or a new expedition when requested; do not secretly alter the result. |
| Development grows into a universal RPG platform | Complete one bounded adventure and the real operating loop before generalizing rules or adding elaborate production features. |

## Planning the first implementation specs

Use these dependencies when proposing work. Start at the [foundation index](README.md) and open the relevant contract. The first implementation spec supplies the Rust workspace and its first exercised Unfolded dependency. The owner selects and activates that work separately.

1. Establish G0's exact private sources and distribution boundaries without showing the owner adventure secrets.
2. Prove G1 with the smallest original scenario and real subscription-authenticated clients. Include long waits, fresh-context recovery and read-isolation probes.
3. Build the authoritative state/decision/event model and meaningful invariant tests before extensive UI or campaign authoring.
4. Implement the first game's required rules from the actual source corpus, then admit the authored PCs and complete adventure.
5. Add the conversation/map interface, private preparation, continuity retrieval, handover and stable transcript export around that same core.
6. Run the full acceptance plan and report what actually passed, what remains unproven, and any proposed scope changes.

Do not begin by writing a huge GM prompt, a generic rules engine for several games, or a renderer disconnected from a real game loop. The deliverable is a working persistent table where agents can independently and faithfully play the owner's characters through a complete adventure.
